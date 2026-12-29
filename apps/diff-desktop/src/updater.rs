use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ring::digest::{Context as Sha256Context, SHA256};
use ring::signature::{ED25519, Ed25519KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tracing::{info, warn};

pub const GITHUB_RELEASES_LATEST_URL: &str = "https://github.com/xKrysti4n/diff/releases/latest";
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/xKrysti4n/diff/releases/latest";

/// Pinned Ed25519 release signing public key (minisign public key `0DC9F38E59A1B67B`).
/// Override at build time via `DIFF_UPDATE_PUBLIC_KEY` when rotating keys.
pub const DEFAULT_UPDATE_PUBLIC_KEY: &str =
    "RWR7tqFZjvPJDQ3U8Cq7VtBznqRXm5YmHYbIyr7gG/4WkEVDh3zT3Zxg";

pub const SIGNATURE_FORMAT_VERSION: u32 = 1;
pub const SIGNATURE_ALGORITHM: &str = "ed25519-sha256";
const SIGNATURE_DOMAIN_PREFIX: &str = "diff-release-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: Option<String>,
    pub html_url: Option<String>,
    pub download_url: Option<String>,
    pub signature_url: Option<String>,
    pub asset_name: Option<String>,
    pub is_installer: bool,
}

/// Detached cryptographic signature envelope shipped as `<artifact>.sig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSignature {
    pub version: u32,
    pub algorithm: String,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    pub signature: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedArtifact {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

/// Returns the trusted Ed25519 public key configured for this build.
pub fn configured_public_key() -> &'static str {
    option_env!("DIFF_UPDATE_PUBLIC_KEY").unwrap_or(DEFAULT_UPDATE_PUBLIC_KEY)
}

/// Validated 32-byte Ed25519 public key used to verify signed release artifacts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrustedPublicKey([u8; 32]);

impl TrustedPublicKey {
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn verify(&self, message: &[u8], signature: &[u8]) -> Result<(), String> {
        UnparsedPublicKey::new(&ED25519, &self.0)
            .verify(message, signature)
            .map_err(|_| {
                "Update signature verification failed against the trusted release key; rejecting update."
                    .to_string()
            })
    }
}

/// Parses a trusted Ed25519 public key from:
/// - a raw 32-byte standard base64 string,
/// - a minisign public key line (`RWR...`, 42 bytes: `"Ed"` + 8-byte key ID + 32-byte key), or
/// - a base64-encoded two-line minisign public key block.
pub fn parse_verifying_key(raw: &str) -> Result<TrustedPublicKey, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Trusted update public key is not configured.".into());
    }

    if let Ok(key) = decode_key_line(trimmed) {
        return Ok(key);
    }

    // Handle full two-line minisign pubkey block (either plain or base64-wrapped)
    let text = if let Ok(bytes) = BASE64.decode(trimmed) {
        String::from_utf8(bytes).ok()
    } else {
        Some(trimmed.to_string())
    };

    if let Some(block) = text {
        for line in block.lines().map(str::trim) {
            if line.is_empty() || line.starts_with("untrusted comment:") {
                continue;
            }
            if let Ok(key) = decode_key_line(line) {
                return Ok(key);
            }
        }
    }

    Err("Trusted update public key is malformed or unsupported.".into())
}

fn decode_key_line(line: &str) -> Result<TrustedPublicKey, String> {
    let trimmed = line.trim();
    let bytes = BASE64
        .decode(trimmed)
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(trimmed))
        .map_err(|_| "Invalid base64 public key".to_string())?;
    let key_bytes: [u8; 32] = match bytes.len() {
        32 => bytes
            .try_into()
            .map_err(|_| "Invalid 32-byte Ed25519 public key".to_string())?,
        // Minisign Ed25519 public key layout: 2-byte algorithm id ("Ed") + 8-byte key id + 32-byte key.
        42 if &bytes[0..2] == b"Ed" => bytes[10..42]
            .try_into()
            .map_err(|_| "Invalid minisign Ed25519 public key".to_string())?,
        _ => {
            return Err(format!(
                "Unexpected Ed25519 public key length ({} bytes)",
                bytes.len()
            ));
        }
    };
    if key_bytes.iter().all(|&b| b == 0) {
        return Err("Ed25519 public key cannot be all zeros.".into());
    }
    Ok(TrustedPublicKey(key_bytes))
}

/// Parses a base64-encoded 32-byte Ed25519 signing seed (or 64-byte keypair).
pub fn parse_signing_key(raw: &str) -> Result<Ed25519KeyPair, String> {
    let bytes = BASE64
        .decode(raw.trim())
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(raw.trim()))
        .map_err(|e| format!("Invalid base64 signing key: {e}"))?;
    let seed: [u8; 32] = match bytes.len() {
        32 => bytes
            .try_into()
            .map_err(|_| "Invalid 32-byte signing key".to_string())?,
        64 => bytes[0..32]
            .try_into()
            .map_err(|_| "Invalid 64-byte signing keypair".to_string())?,
        other => {
            return Err(format!(
                "Expected 32-byte Ed25519 seed (or 64-byte keypair), got {other} bytes"
            ));
        }
    };
    Ed25519KeyPair::from_seed_unchecked(&seed)
        .map_err(|e| format!("Invalid Ed25519 signing seed: {e}"))
}

fn canonical_signing_payload(file_name: &str, size: u64, sha256_hex: &str) -> String {
    format!("{SIGNATURE_DOMAIN_PREFIX}\n{file_name}\n{size}\n{sha256_hex}\n")
}

/// Computes the streaming SHA-256 hex digest and exact byte length of a file on disk.
pub fn compute_file_sha256(path: &Path) -> Result<(u64, String), String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| format!("Failed to open update artifact {}: {e}", path.display()))?;
    let mut hasher = Sha256Context::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    let mut total_bytes: u64 = 0;

    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed to read update artifact {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total_bytes = total_bytes
            .checked_add(n as u64)
            .ok_or_else(|| "Update artifact size overflow".to_string())?;
    }

    let digest = hasher.finish();
    Ok((total_bytes, hex_encode_lower(digest.as_ref())))
}

fn hex_encode_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Creates a detached `UpdateSignature` envelope for `artifact_path` using an Ed25519 keypair.
pub fn sign_artifact(
    artifact_path: &Path,
    file_name: &str,
    signing_key: &Ed25519KeyPair,
) -> Result<UpdateSignature, String> {
    validate_safe_file_name(file_name)?;
    let (size, sha256) = compute_file_sha256(artifact_path)?;
    if size == 0 {
        return Err("Refusing to sign an empty update artifact.".into());
    }
    let payload = canonical_signing_payload(file_name, size, &sha256);
    let sig = signing_key.sign(payload.as_bytes());
    Ok(UpdateSignature {
        version: SIGNATURE_FORMAT_VERSION,
        algorithm: SIGNATURE_ALGORITHM.to_string(),
        file: file_name.to_string(),
        size,
        sha256,
        signature: BASE64.encode(sig.as_ref()),
    })
}

fn validate_safe_file_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.contains('\0')
    {
        return Err(format!("Unsafe update file name: {name}"));
    }
    Ok(())
}

/// Strictly verifies a downloaded update artifact against its detached `.sig` envelope
/// and a trusted Ed25519 public key before any installation or extraction occurs.
pub fn verify_artifact_signature(
    artifact_path: &Path,
    expected_file_name: &str,
    signature_json: &[u8],
    trusted_public_key: &str,
) -> Result<VerifiedArtifact, String> {
    validate_safe_file_name(expected_file_name)?;
    let verifying_key = parse_verifying_key(trusted_public_key)?;

    if signature_json.is_empty() {
        return Err("Update signature is missing or empty; rejecting update.".into());
    }
    let envelope: UpdateSignature = serde_json::from_slice(signature_json)
        .map_err(|e| format!("Update signature file is invalid JSON: {e}"))?;

    if envelope.version != SIGNATURE_FORMAT_VERSION {
        return Err(format!(
            "Unsupported update signature format version {} (expected {SIGNATURE_FORMAT_VERSION}).",
            envelope.version
        ));
    }
    if envelope.algorithm != SIGNATURE_ALGORITHM {
        return Err(format!(
            "Unsupported update signature algorithm '{}' (expected '{SIGNATURE_ALGORITHM}').",
            envelope.algorithm
        ));
    }
    if envelope.file != expected_file_name {
        return Err(format!(
            "Update signature is bound to '{}' instead of expected '{expected_file_name}'.",
            envelope.file
        ));
    }
    if envelope.size == 0 {
        return Err("Update signature declares an empty artifact; rejecting update.".into());
    }

    let (actual_size, actual_sha256) = compute_file_sha256(artifact_path)?;
    if actual_size == 0 {
        return Err("Downloaded update package is empty; rejecting update.".into());
    }
    if actual_size != envelope.size {
        return Err(format!(
            "Update package size mismatch (got {actual_size} bytes, signed {} bytes).",
            envelope.size
        ));
    }

    let signed_sha256 = envelope.sha256.trim().to_ascii_lowercase();
    if signed_sha256.len() != 64 || actual_sha256 != signed_sha256 {
        return Err("Update package SHA-256 digest does not match signed metadata.".into());
    }

    let sig_bytes = BASE64
        .decode(envelope.signature.trim())
        .map_err(|_| "Update signature contains invalid base64.".to_string())?;
    if sig_bytes.len() != 64 {
        return Err("Update signature has invalid Ed25519 length (expected 64 bytes).".into());
    }

    let payload = canonical_signing_payload(&envelope.file, envelope.size, &signed_sha256);
    verifying_key.verify(payload.as_bytes(), &sig_bytes)?;

    Ok(VerifiedArtifact {
        file: envelope.file,
        size: actual_size,
        sha256: actual_sha256,
    })
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw
        .trim()
        .trim_start_matches('v')
        .split(['-', '+'])
        .next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(r), Some(c)) => r > c,
        _ => {
            let r = remote.trim().trim_start_matches('v');
            let c = current.trim().trim_start_matches('v');
            !r.is_empty() && r != c
        }
    }
}

pub fn is_installed_deployment() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("unins000.exe").exists()))
        .unwrap_or(false)
}

fn extract_tag_from_release_url(url: &str) -> Option<String> {
    let (_, after) = url.split_once("/releases/tag/")?;
    let tag = after.split(['?', '#', '/']).next()?.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

async fn url_exists(client: &reqwest::Client, url: &str) -> bool {
    client
        .head(url)
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

/// Primary rate-limit-free check via `github.com/.../releases/latest` redirect.
/// Never hits `api.github.com` (which rate-limits unauthenticated IPs to 60 req/hr with HTTP 403).
async fn check_latest_via_redirect(
    client: &reqwest::Client,
) -> Result<Option<ReleaseInfo>, String> {
    let no_redirect_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("diff-desktop/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let resp = no_redirect_client
        .head(GITHUB_RELEASES_LATEST_URL)
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    let Some(loc) = location else {
        return Err(format!(
            "Unexpected releases redirect response (HTTP {})",
            resp.status().as_u16()
        ));
    };

    let Some(raw_tag) = extract_tag_from_release_url(&loc) else {
        return Ok(None);
    };

    let version = raw_tag.trim_start_matches('v').to_string();
    let current = env!("CARGO_PKG_VERSION");
    if version.is_empty() || !is_newer_version(&version, current) {
        return Ok(None);
    }

    let setup_name = format!("diff-{version}-setup.exe");
    let setup_url =
        format!("https://github.com/xKrysti4n/diff/releases/download/{raw_tag}/{setup_name}");
    let setup_sig_url = format!("{setup_url}.sig");
    let portable_name = format!("diff-{version}-windows-x86_64-portable.zip");
    let portable_url =
        format!("https://github.com/xKrysti4n/diff/releases/download/{raw_tag}/{portable_name}");
    let portable_sig_url = format!("{portable_url}.sig");

    let installed = is_installed_deployment();
    let prefer_setup = installed;

    let candidates = if prefer_setup {
        [
            (setup_name, setup_url, setup_sig_url, true),
            (portable_name, portable_url, portable_sig_url, false),
        ]
    } else {
        [
            (portable_name, portable_url, portable_sig_url, false),
            (setup_name, setup_url, setup_sig_url, true),
        ]
    };

    let mut chosen = (None, None, None, false);
    for (name, url, sig_url, is_inst) in candidates {
        if url_exists(client, &url).await && url_exists(client, &sig_url).await {
            chosen = (Some(name), Some(url), Some(sig_url), is_inst);
            break;
        }
    }

    Ok(Some(ReleaseInfo {
        version,
        notes: None,
        html_url: Some(loc),
        asset_name: chosen.0,
        download_url: chosen.1,
        signature_url: chosen.2,
        is_installer: chosen.3,
    }))
}

pub async fn check_latest_release() -> Result<Option<ReleaseInfo>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent(format!("diff-desktop/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    // Prefer the rate-limit-free web redirect first; fall back to GitHub REST API only if needed.
    match check_latest_via_redirect(&client).await {
        Ok(res) => return Ok(res),
        Err(err) => {
            tracing::debug!(error = %err, "Redirect release check failed, falling back to GitHub API");
        }
    }

    let resp = client
        .get(GITHUB_LATEST_RELEASE_API)
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if resp.status() == reqwest::StatusCode::FORBIDDEN {
        return Err("GitHub API rate limit reached — try again in a few minutes.".into());
    }
    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases returned HTTP {}",
            resp.status().as_u16()
        ));
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid release response: {e}"))?;

    let tag = body
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches('v');

    let current = env!("CARGO_PKG_VERSION");
    if tag.is_empty() || !is_newer_version(tag, current) {
        return Ok(None);
    }

    let notes = body
        .get("body")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let html_url = body
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let mut assets_by_name: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut setup_asset: Option<(String, String)> = None;
    let mut portable_asset: Option<(String, String)> = None;

    if let Some(assets) = body.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            let Some(name) = asset.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(url) = asset.get("browser_download_url").and_then(|v| v.as_str()) else {
                continue;
            };
            assets_by_name.insert(name.to_string(), url.to_string());
            let lower = name.to_ascii_lowercase();
            if lower.ends_with("-setup.exe") && !lower.contains("debug") {
                setup_asset = Some((name.to_string(), url.to_string()));
            } else if lower.ends_with(".zip") && lower.contains("windows") {
                portable_asset = Some((name.to_string(), url.to_string()));
            }
        }
    }

    let attach_sig = |pair: Option<(String, String)>, is_inst: bool| {
        pair.and_then(|(name, url)| {
            let sig_name = format!("{name}.sig");
            assets_by_name
                .get(&sig_name)
                .cloned()
                .map(|sig_url| (name, url, sig_url, is_inst))
        })
    };

    let installed = is_installed_deployment();
    let chosen = if installed {
        attach_sig(setup_asset, true).or_else(|| attach_sig(portable_asset, false))
    } else {
        attach_sig(portable_asset, false).or_else(|| attach_sig(setup_asset, true))
    };

    let (asset_name, download_url, signature_url, is_installer) = match chosen {
        Some((n, u, s, inst)) => (Some(n), Some(u), Some(s), inst),
        None => (None, None, None, false),
    };

    Ok(Some(ReleaseInfo {
        version: tag.to_string(),
        notes,
        html_url,
        download_url,
        signature_url,
        asset_name,
        is_installer,
    }))
}

/// Downloads an update package and its detached `.sig` file into `%TEMP%\diff-updates`,
/// verifies the Ed25519 signature and SHA-256 digest against the trusted public key,
/// and deletes any unverified/corrupted files immediately on failure.
pub async fn download_and_verify_update<F>(
    download_url: &str,
    signature_url: Option<&str>,
    asset_name: &str,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u8) + Send,
{
    let trusted_key = configured_public_key();
    // Fail fast before downloading large payloads if key configuration is broken.
    let _ = parse_verifying_key(trusted_key)?;

    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid update asset name.".to_string())?;
    validate_safe_file_name(safe_name)?;

    let sig_url = signature_url
        .map(str::to_string)
        .unwrap_or_else(|| format!("{download_url}.sig"));

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .user_agent(format!("diff-desktop/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Failed to initialize download client: {e}"))?;

    // 1. Fetch detached signature first so missing/unsigned releases are rejected immediately.
    let sig_resp = client
        .get(&sig_url)
        .send()
        .await
        .map_err(|e| format!("Failed to download update signature: {e}"))?;
    if !sig_resp.status().is_success() {
        return Err(format!(
            "Update signature is missing or unavailable (HTTP {}); refusing unsigned update.",
            sig_resp.status().as_u16()
        ));
    }
    let sig_bytes = sig_resp
        .bytes()
        .await
        .map_err(|e| format!("Failed to read update signature: {e}"))?;
    if sig_bytes.len() > 64 * 1024 {
        return Err("Update signature file exceeds maximum allowed size.".into());
    }

    // 2. Download the update payload to a staging `.part` file.
    let resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Failed to download update: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Update download failed (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let total_len = resp.content_length();
    let updates_dir = std::env::temp_dir().join("diff-updates");
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updates directory: {e}"))?;

    let dest = updates_dir.join(safe_name);
    let tmp_dest = updates_dir.join(format!("{safe_name}.{}.part", std::process::id()));

    let mut file = tokio::fs::File::create(&tmp_dest)
        .await
        .map_err(|e| format!("Failed to create temp update file: {e}"))?;

    let mut resp = resp;
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;

    while let Some(bytes) = resp.chunk().await.map_err(|e| {
        let _ = std::fs::remove_file(&tmp_dest);
        format!("Download interrupted: {e}")
    })? {
        if let Err(e) = file.write_all(&bytes).await {
            let _ = std::fs::remove_file(&tmp_dest);
            return Err(format!("Failed to write update file: {e}"));
        }
        downloaded += bytes.len() as u64;
        if let Some(total) = total_len {
            if total > 0 {
                let pct = ((downloaded.saturating_mul(100)) / total).min(99) as u8;
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
    }

    if let Err(e) = file.flush().await {
        let _ = std::fs::remove_file(&tmp_dest);
        return Err(format!("Failed to flush update file: {e}"));
    }
    drop(file);

    // 3. Cryptographically verify the staged file before finalizing or applying.
    match verify_artifact_signature(&tmp_dest, safe_name, &sig_bytes, trusted_key) {
        Ok(verified) => {
            info!(
                file = %verified.file,
                bytes = verified.size,
                sha256 = %verified.sha256,
                "Verified signed diff update package"
            );
        }
        Err(err) => {
            warn!(error = %err, path = %tmp_dest.display(), "Rejected update package");
            let _ = std::fs::remove_file(&tmp_dest);
            return Err(err);
        }
    }

    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp_dest, &dest)
        .map_err(|e| format!("Failed to finalize verified update file: {e}"))?;

    on_progress(100);
    Ok(dest)
}

#[cfg(windows)]
fn escape_ps_single_quoted(s: &str) -> String {
    s.replace('\'', "''")
}

/// Builds the PowerShell self-update script with rollback protection so a failed upgrade
/// always preserves the existing working installation and user settings/favorites.
#[cfg(windows)]
pub fn build_self_update_script(
    pid: u32,
    downloaded_path: &Path,
    install_dir: &Path,
    current_exe: &Path,
    updates_dir: &Path,
    is_installer: bool,
) -> String {
    let dl_ps = escape_ps_single_quoted(&downloaded_path.display().to_string());
    let dir_ps = escape_ps_single_quoted(&install_dir.display().to_string());
    let exe_ps = escape_ps_single_quoted(&current_exe.display().to_string());
    let log_ps = escape_ps_single_quoted(
        &updates_dir
            .join("last-update-error.log")
            .display()
            .to_string(),
    );

    let apply_body = if is_installer {
        format!(
            r#"try {{
    $proc = Start-Process -FilePath '{dl_ps}' -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', '/DIR="{dir_ps}"') -PassThru -Wait
    if ($proc.ExitCode -ne 0) {{
        throw "Installer exited with code $($proc.ExitCode)"
    }}
}} catch {{
    Set-Content -LiteralPath '{log_ps}' -Value "Installer update failed: $($_.Exception.Message)" -Encoding UTF8 -ErrorAction SilentlyContinue
}} finally {{
    Remove-Item -LiteralPath '{dl_ps}' -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400
    if (Test-Path -LiteralPath '{exe_ps}') {{
        Start-Process -FilePath '{exe_ps}'
    }}
}}
"#
        )
    } else {
        let extract_ps = escape_ps_single_quoted(
            &updates_dir
                .join(format!("extracted-{pid}"))
                .display()
                .to_string(),
        );
        let backup_ps = escape_ps_single_quoted(
            &install_dir
                .join(format!(".diff-rollback-{pid}"))
                .display()
                .to_string(),
        );
        format!(
            r#"$required = @('diff-desktop.exe', 'diff-service.exe', 'diff-overlay.exe')
$backedUp = $false
try {{
    Remove-Item -LiteralPath '{extract_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    Expand-Archive -LiteralPath '{dl_ps}' -DestinationPath '{extract_ps}' -Force

    # Verify archive contains all required non-empty binaries before modifying install_dir.
    $staged = @{{}}
    foreach ($bin in $required) {{
        $match = Get-ChildItem -LiteralPath '{extract_ps}' -Recurse -File |
            Where-Object {{ $_.Name -ceq $bin }} | Select-Object -First 1
        if (-not $match -or $match.Length -le 0) {{
            throw "Portable update archive is missing required binary: $bin"
        }}
        $staged[$bin] = $match.FullName
    }}

    # Snapshot current working binaries for automatic rollback if copy fails.
    New-Item -ItemType Directory -Force -Path '{backup_ps}' | Out-Null
    foreach ($bin in $required) {{
        $existing = Join-Path '{dir_ps}' $bin
        if (Test-Path -LiteralPath $existing) {{
            Copy-Item -LiteralPath $existing -Destination (Join-Path '{backup_ps}' $bin) -Force
        }}
    }}
    $backedUp = $true

    # Apply staged binaries.
    foreach ($bin in $required) {{
        Copy-Item -LiteralPath $staged[$bin] -Destination (Join-Path '{dir_ps}' $bin) -Force
    }}

    Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
}} catch {{
    Set-Content -LiteralPath '{log_ps}' -Value "Portable update failed (rolled back): $($_.Exception.Message)" -Encoding UTF8 -ErrorAction SilentlyContinue
    if ($backedUp -and (Test-Path -LiteralPath '{backup_ps}')) {{
        foreach ($bin in $required) {{
            $bak = Join-Path '{backup_ps}' $bin
            if (Test-Path -LiteralPath $bak) {{
                Copy-Item -LiteralPath $bak -Destination (Join-Path '{dir_ps}' $bin) -Force -ErrorAction SilentlyContinue
            }}
        }}
        Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    }}
}} finally {{
    Remove-Item -LiteralPath '{extract_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath '{dl_ps}' -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 250
    if (Test-Path -LiteralPath '{exe_ps}') {{
        Start-Process -FilePath '{exe_ps}'
    }}
}}
"#
        )
    };

    format!(
        r#"$ErrorActionPreference = 'Stop'
$targetPid = {pid}
for ($i = 0; $i -lt 150; $i++) {{
    if (-not (Get-Process -Id $targetPid -ErrorAction SilentlyContinue)) {{
        break
    }}
    Start-Sleep -Milliseconds 100
}}
Get-Process -Name 'diff-overlay','diff-service','diff-desktop' -ErrorAction SilentlyContinue |
    Where-Object {{ $_.Path -and (Split-Path -Parent $_.Path) -ieq '{dir_ps}' }} |
    Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 250
{apply_body}
"#
    )
}

#[cfg(windows)]
pub fn launch_self_update(downloaded_path: &Path, is_installer: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to resolve install directory".to_string())?;
    let pid = std::process::id();

    let updates_dir = std::env::temp_dir().join("diff-updates");
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updater script dir: {e}"))?;
    let script_path = updates_dir.join("apply-update.ps1");

    let script = build_self_update_script(
        pid,
        downloaded_path,
        install_dir,
        &current_exe,
        &updates_dir,
        is_installer,
    );

    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to write updater helper script: {e}"))?;

    std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to launch self-updater: {e}"))?;

    info!(
        installer = is_installer,
        path = %downloaded_path.display(),
        "Launched detached self-updater; exiting current process"
    );
    Ok(())
}

#[cfg(not(windows))]
pub fn launch_self_update(_downloaded_path: &Path, _is_installer: bool) -> Result<(), String> {
    tracing::warn!("Self-update apply is currently supported on Windows only");
    Err("Automatic installation is currently supported on Windows only.".into())
}

#[cfg(test)]
mod tests {
    use ring::signature::KeyPair;

    use super::*;

    fn test_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "diff-updater-test-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("v0.2.1", "0.2.0"));
        assert!(is_newer_version("0.3.0", "0.2.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.1.9", "0.2.0"));
        assert!(!is_newer_version("v0.2.0-beta.1", "0.2.0"));
    }

    #[test]
    fn parses_default_pinned_minisign_public_key() {
        parse_verifying_key(DEFAULT_UPDATE_PUBLIC_KEY)
            .expect("default pinned minisign public key must parse cleanly");
        assert!(parse_verifying_key("").is_err());
        assert!(parse_verifying_key("not-valid-base64!!!").is_err());
    }

    #[test]
    fn signed_update_verification_accepts_valid_and_rejects_tampered_or_missing() {
        let dir = test_temp_dir("sig");
        let artifact = dir.join("diff-0.3.0-setup.exe");
        std::fs::write(&artifact, b"synthetic-signed-installer-payload-v1").unwrap();

        let signing_key = Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).unwrap();
        let pub_b64 = BASE64.encode(signing_key.public_key().as_ref());

        let sig = sign_artifact(&artifact, "diff-0.3.0-setup.exe", &signing_key).unwrap();
        let sig_json = serde_json::to_vec(&sig).unwrap();

        // 1. Valid artifact + matching signature + trusted public key succeeds.
        let verified =
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &pub_b64)
                .expect("valid signed artifact must verify");
        assert_eq!(verified.file, "diff-0.3.0-setup.exe");
        assert_eq!(verified.size, 37);

        // 2. Missing / empty signature is rejected.
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", b"", &pub_b64).is_err()
        );

        // 3. Wrong public key is rejected.
        let other_key = Ed25519KeyPair::from_seed_unchecked(&[9u8; 32]).unwrap();
        let other_pub = BASE64.encode(other_key.public_key().as_ref());
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &other_pub)
                .is_err()
        );

        // 4. Renamed/substituted filename is rejected.
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.1-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );

        // 5. Modified artifact bytes are rejected (even with identical length!).
        std::fs::write(&artifact, b"synthetic-TAMPER-installer-payload-v1").unwrap();
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );

        // 6. Corrupted signature bytes are rejected.
        std::fs::write(&artifact, b"synthetic-signed-installer-payload-v1").unwrap();
        let mut bad_sig = sig.clone();
        bad_sig.signature = BASE64.encode([0u8; 64]);
        let bad_sig_json = serde_json::to_vec(&bad_sig).unwrap();
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &bad_sig_json, &pub_b64)
                .is_err()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn portable_rollback_preserves_working_installation_on_corrupt_archive() {
        let root = test_temp_dir("rollback");
        let install_dir = root.join("install");
        let updates_dir = root.join("updates");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::create_dir_all(&updates_dir).unwrap();

        let desktop = install_dir.join("diff-desktop.exe");
        let service = install_dir.join("diff-service.exe");
        let overlay = install_dir.join("diff-overlay.exe");
        std::fs::write(&desktop, b"original-desktop-v1").unwrap();
        std::fs::write(&service, b"original-service-v1").unwrap();
        std::fs::write(&overlay, b"original-overlay-v1").unwrap();

        // Create an invalid/corrupted ZIP package to trigger rollback path.
        let bad_zip = updates_dir.join("diff-9.9.9-windows-x86_64-portable.zip");
        std::fs::write(&bad_zip, b"not-a-valid-zip-archive").unwrap();

        // Use a non-existent PID (999999) and pass a dummy marker exe path so Start-Process is skipped.
        let dummy_relaunch = root.join("never-exists.exe");
        let script = build_self_update_script(
            999_999,
            &bad_zip,
            &install_dir,
            &dummy_relaunch,
            &updates_dir,
            false,
        );
        let script_path = updates_dir.join("test-rollback.ps1");
        std::fs::write(&script_path, script).unwrap();

        let status = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&script_path)
            .status()
            .expect("run rollback script");
        assert!(
            status.success(),
            "rollback helper should handle error cleanly"
        );

        // Existing installation must be completely preserved!
        assert_eq!(std::fs::read(&desktop).unwrap(), b"original-desktop-v1");
        assert_eq!(std::fs::read(&service).unwrap(), b"original-service-v1");
        assert_eq!(std::fs::read(&overlay).unwrap(), b"original-overlay-v1");
        assert!(updates_dir.join("last-update-error.log").exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
