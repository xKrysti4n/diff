//! Release artifact signing and verification helper (`diff-sign`).
//!
//! Subcommands:
//! - `diff-sign sign <artifact> [--key-env VAR]` — writes `<artifact>.sig` using an Ed25519 key.
//! - `diff-sign verify <artifact> <sig> [--pubkey KEY]` — strictly verifies `<artifact>` against `<sig>`.
//! - `diff-sign pubkey [--key-env VAR]` — prints the base64 Ed25519 public key for a signing key.
//! - `diff-sign check-key [--key-env VAR] [--pubkey KEY]` — verifies that the signing key matches the trusted public key.

use std::path::PathBuf;

use diff_desktop::updater::{
    configured_public_key, parse_signing_key, sign_artifact, signing_key_public_base64,
    verify_artifact_signature, verify_signing_key_matches_public_key,
};

fn usage() -> ! {
    eprintln!(
        "Usage:\n  diff-sign sign <artifact> [--key-env DIFF_UPDATE_SIGNING_KEY]\n  diff-sign verify <artifact> <sig> [--pubkey <key>]\n  diff-sign pubkey [--key-env DIFF_UPDATE_SIGNING_KEY]\n  diff-sign check-key [--key-env DIFF_UPDATE_SIGNING_KEY] [--pubkey <key>]"
    );
    std::process::exit(2);
}

fn load_signing_key(key_env: &str) -> ring::signature::Ed25519KeyPair {
    let raw_key = std::env::var(key_env).unwrap_or_else(|_| {
        eprintln!("Missing signing key in environment variable {key_env}");
        std::process::exit(1);
    });
    parse_signing_key(&raw_key).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    })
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

            let signing_key = load_signing_key(&key_env);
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
        "pubkey" => {
            let mut key_env = "DIFF_UPDATE_SIGNING_KEY".to_string();
            let mut idx = 1;
            while idx < args.len() {
                if args[idx] == "--key-env" && idx + 1 < args.len() {
                    key_env = args[idx + 1].clone();
                    idx += 2;
                } else {
                    usage();
                }
            }
            let signing_key = load_signing_key(&key_env);
            println!("{}", signing_key_public_base64(&signing_key));
        }
        "check-key" => {
            let mut key_env = "DIFF_UPDATE_SIGNING_KEY".to_string();
            let mut pubkey = configured_public_key().to_string();
            let mut idx = 1;
            while idx < args.len() {
                if args[idx] == "--key-env" && idx + 1 < args.len() {
                    key_env = args[idx + 1].clone();
                    idx += 2;
                } else if args[idx] == "--pubkey" && idx + 1 < args.len() {
                    pubkey = args[idx + 1].clone();
                    idx += 2;
                } else {
                    usage();
                }
            }
            let signing_key = load_signing_key(&key_env);
            if let Err(err) = verify_signing_key_matches_public_key(&signing_key, &pubkey) {
                eprintln!("{err}");
                std::process::exit(1);
            }
            println!("Signing key matches configured trusted public key.");
        }
        _ => usage(),
    }
}
