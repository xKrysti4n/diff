//! Release artifact signing and verification helper (`diff-sign`).
//!
//! Subcommands:
//! - `diff-sign sign <artifact> [--key-env VAR]` — writes `<artifact>.sig` using an Ed25519 key.
//! - `diff-sign verify <artifact> <sig> [--pubkey KEY]` — strictly verifies `<artifact>` against `<sig>`.

use std::path::PathBuf;

use diff_desktop::updater::{
    configured_public_key, parse_signing_key, sign_artifact, verify_artifact_signature,
};

fn usage() -> ! {
    eprintln!(
        "Usage:\n  diff-sign sign <artifact> [--key-env DIFF_UPDATE_SIGNING_KEY]\n  diff-sign verify <artifact> <sig> [--pubkey <key>]"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }

    match args[0].as_str() {
        "sign" => {
            if args.len() < 2 {
                usage();
            }
            let artifact = PathBuf::from(&args[1]);
            let mut key_env = "DIFF_UPDATE_SIGNING_KEY".to_string();
            let mut idx = 2;
            while idx < args.len() {
                if args[idx] == "--key-env" && idx + 1 < args.len() {
                    key_env = args[idx + 1].clone();
                    idx += 2;
                } else {
                    usage();
                }
            }

            let raw_key = std::env::var(&key_env).unwrap_or_else(|_| {
                eprintln!("Missing signing key in environment variable {key_env}");
                std::process::exit(1);
            });
            let signing_key = parse_signing_key(&raw_key).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1);
            });
            let file_name = artifact
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_else(|| {
                    eprintln!("Invalid artifact file path");
                    std::process::exit(1);
                });
            let envelope = sign_artifact(&artifact, file_name, &signing_key).unwrap_or_else(|e| {
                eprintln!("Signing failed: {e}");
                std::process::exit(1);
            });
            let sig_path = PathBuf::from(format!("{}.sig", artifact.display()));
            let body = serde_json::to_string_pretty(&envelope).expect("serialize signature");
            std::fs::write(&sig_path, format!("{body}\n")).unwrap_or_else(|e| {
                eprintln!("Failed to write {}: {e}", sig_path.display());
                std::process::exit(1);
            });
            println!("Signed {} -> {}", artifact.display(), sig_path.display());
        }
        "verify" => {
            if args.len() < 3 {
                usage();
            }
            let artifact = PathBuf::from(&args[1]);
            let sig_path = PathBuf::from(&args[2]);
            let mut pubkey = configured_public_key().to_string();
            let mut idx = 3;
            while idx < args.len() {
                if args[idx] == "--pubkey" && idx + 1 < args.len() {
                    pubkey = args[idx + 1].clone();
                    idx += 2;
                } else {
                    usage();
                }
            }
            let file_name = artifact
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_else(|| {
                    eprintln!("Invalid artifact file path");
                    std::process::exit(1);
                });
            let sig_bytes = std::fs::read(&sig_path).unwrap_or_else(|e| {
                eprintln!("Failed to read {}: {e}", sig_path.display());
                std::process::exit(1);
            });
            match verify_artifact_signature(&artifact, file_name, &sig_bytes, &pubkey) {
                Ok(verified) => {
                    println!(
                        "Verified {} ({} bytes, sha256={})",
                        verified.file, verified.size, verified.sha256
                    );
                }
                Err(err) => {
                    eprintln!("Verification failed: {err}");
                    std::process::exit(1);
                }
            }
        }
        _ => usage(),
    }
}
