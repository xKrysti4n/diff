use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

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
/// Maximum permitted release artifact size (256 MiB) to guard against oversized downloads.
pub const MAX_UPDATE_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;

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

/// Resolves the trusted Ed25519 public key from an optional build-time override,
/// ignoring missing, empty, or whitespace-only overrides so an unset CI secret
/// (`DIFF_UPDATE_PUBLIC_KEY=""`) can never wipe out the pinned production key.
pub fn resolve_configured_public_key(env_override: Option<&str>) -> &str {
    env_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_UPDATE_PUBLIC_KEY)
}

/// Returns the trusted Ed25519 public key configured for this build.
pub fn configured_public_key() -> &'static str {
    resolve_configured_public_key(option_env!("DIFF_UPDATE_PUBLIC_KEY"))
}

/// Returns the raw 32-byte Ed25519 public key of a signing keypair encoded as standard base64.
pub fn signing_key_public_base64(signing_key: &Ed25519KeyPair) -> String {
    use ring::signature::KeyPair as _;
    BASE64.encode(signing_key.public_key().as_ref())
}

/// Verifies that an Ed25519 signing keypair corresponds to the given trusted public key.
pub fn verify_signing_key_matches_public_key(
    signing_key: &Ed25519KeyPair,
    trusted_public_key: &str,
) -> Result<(), String> {
    use ring::signature::KeyPair as _;
    let expected = parse_verifying_key(trusted_public_key)?;
    if signing_key.public_key().as_ref() != expected.as_bytes() {
        return Err(
            "Signing key public half does not match the configured trusted update public key."
                .into(),
        );
    }
    Ok(())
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

/// Validates a detached `.sig` envelope's schema, bounds, filename binding, and Ed25519
/// cryptographic signature BEFORE downloading the full update payload.
pub fn verify_signature_envelope_metadata(
    expected_file_name: &str,
    signature_json: &[u8],
    trusted_public_key: &str,
) -> Result<UpdateSignature, String> {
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
    if envelope.size > MAX_UPDATE_ARCHIVE_BYTES {
        return Err(format!(
            "Update signature declares oversized artifact ({} bytes > {} byte limit).",
            envelope.size, MAX_UPDATE_ARCHIVE_BYTES
        ));
    }

    let signed_sha256 = envelope.sha256.trim().to_ascii_lowercase();
    if signed_sha256.len() != 64 || !signed_sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Update signature contains an invalid SHA-256 hex digest.".into());
    }

    let sig_bytes = BASE64
        .decode(envelope.signature.trim())
        .map_err(|_| "Update signature contains invalid base64.".to_string())?;
    if sig_bytes.len() != 64 {
        return Err("Update signature has invalid Ed25519 length (expected 64 bytes).".into());
    }

    let payload = canonical_signing_payload(&envelope.file, envelope.size, &signed_sha256);
    verifying_key.verify(payload.as_bytes(), &sig_bytes)?;

    Ok(UpdateSignature {
        sha256: signed_sha256,
        ..envelope
    })
}

/// Strictly verifies a downloaded update artifact against its detached `.sig` envelope
/// and a trusted Ed25519 public key before any installation or extraction occurs.
pub fn verify_artifact_signature(
    artifact_path: &Path,
    expected_file_name: &str,
    signature_json: &[u8],
    trusted_public_key: &str,
) -> Result<VerifiedArtifact, String> {
    let envelope =
        verify_signature_envelope_metadata(expected_file_name, signature_json, trusted_public_key)?;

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
    if actual_sha256 != envelope.sha256 {
        return Err("Update package SHA-256 digest does not match signed metadata.".into());
    }

    Ok(VerifiedArtifact {
        file: envelope.file,
        size: actual_size,
        sha256: actual_sha256,
    })
}

/// Verifies an in-memory signed file (for example a Velopack `releases.*.json` feed)
/// against its detached `.sig` envelope and a pinned Ed25519 public key.
pub fn verify_signed_bytes(
    file_name: &str,
    bytes: &[u8],
    signature_json: &[u8],
    trusted_public_key: &str,
) -> Result<VerifiedArtifact, String> {
    let envelope =
        verify_signature_envelope_metadata(file_name, signature_json, trusted_public_key)?;
    if bytes.is_empty() {
        return Err("Signed payload is empty; rejecting update.".into());
    }
    if bytes.len() as u64 != envelope.size {
        return Err(format!(
            "Signed payload size mismatch (got {} bytes, signed {} bytes).",
            bytes.len(),
            envelope.size
        ));
    }
    let mut hasher = Sha256Context::new(&SHA256);
    hasher.update(bytes);
    let actual_sha256 = hex_encode_lower(hasher.finish().as_ref());
    if actual_sha256 != envelope.sha256 {
        return Err("Signed payload SHA-256 digest does not match signed metadata.".into());
    }
    Ok(VerifiedArtifact {
        file: envelope.file,
        size: envelope.size,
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
    if is_velopack_installed() {
        return tokio::task::spawn_blocking(velopack_check_latest_sync)
            .await
            .map_err(|err| format!("Update check task failed: {err}"))?;
    }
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

const VELOPACK_REPO: &str = "xKrysti4n/diff";
const VELOPACK_FEED_BASE: &str = "https://github.com/xKrysti4n/diff/releases/latest/download";

static VELOPACK_PENDING: OnceLock<Mutex<Option<velopack::UpdateInfo>>> = OnceLock::new();

fn velopack_pending_cell() -> &'static Mutex<Option<velopack::UpdateInfo>> {
    VELOPACK_PENDING.get_or_init(|| Mutex::new(None))
}

fn is_safe_velopack_path_segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.contains("..")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
}

fn velopack_http_options() -> velopack::download::HttpOptions {
    velopack::download::HttpOptions {
        Headers: vec![velopack::download::HttpHeader {
            Name: "User-Agent".to_string(),
            Value: format!("diff-desktop/{}", env!("CARGO_PKG_VERSION")),
        }],
        TimeoutMilliseconds: 120_000,
    }
}

/// Velopack update source backed by the release feed signed with the pinned Ed25519 key.
///
/// The feed (`releases.<channel>.json`) and its detached `.sig` are verified BEFORE parsing,
/// and package downloads are resolved by version tag so delta chains can reference older
/// releases. Velopack itself additionally verifies every package's size and SHA-256 against
/// the signed feed.
struct SignedFeedSource {
    base_url: String,
    download_base_url: String,
    public_key: String,
}

impl SignedFeedSource {
    fn new(base_url: &str, public_key: String) -> Self {
        Self::with_download_base(
            base_url,
            "https://github.com/xKrysti4n/diff/releases/download",
            public_key,
        )
    }

    fn with_download_base(base_url: &str, download_base_url: &str, public_key: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            download_base_url: download_base_url.trim_end_matches('/').to_string(),
            public_key,
        }
    }
}

impl velopack::sources::UpdateSource for SignedFeedSource {
    fn get_release_feed(
        &self,
        channel: &str,
        _app: &velopack::bundle::Manifest,
        _staged_user_id: &str,
    ) -> Result<velopack::VelopackAssetFeed, velopack::Error> {
        if !is_safe_velopack_path_segment(channel) {
            return Err(velopack::Error::Other(
                "Unsafe Velopack update channel name.".to_string(),
            ));
        }
        let feed_name = format!("releases.{channel}.json");
        let feed_url = format!("{}/{feed_name}", self.base_url);
        let sig_url = format!("{feed_url}.sig");
        let options = velopack_http_options();
        let signature_json = velopack::download::download_url_as_string(&sig_url, Some(&options))?;
        let feed_json = velopack::download::download_url_as_string(&feed_url, Some(&options))?;
        verify_signed_bytes(
            &feed_name,
            feed_json.as_bytes(),
            signature_json.as_bytes(),
            &self.public_key,
        )
        .map_err(|err| velopack::Error::Other(format!("Signed Velopack feed rejected: {err}")))?;
        Ok(serde_json::from_str::<velopack::VelopackAssetFeed>(
            &feed_json,
        )?)
    }

    fn download_release_entry(
        &self,
        asset: &velopack::VelopackAsset,
        local_file: &Path,
        progress_sender: Option<std::sync::mpsc::Sender<i16>>,
    ) -> Result<(), velopack::Error> {
        if !is_safe_velopack_path_segment(&asset.Version)
            || !is_safe_velopack_path_segment(&asset.FileName)
        {
            return Err(velopack::Error::InvalidPackage(
                "Unsafe Velopack asset metadata in signed feed.".to_string(),
            ));
        }
        let tag = format!("v{}", asset.Version);
        let url = format!("{}/{tag}/{}", self.download_base_url, asset.FileName);
        let options = velopack_http_options();
        velopack::download::download_url_to_file(
            &url,
            local_file,
            Some(&options),
            move |percent| {
                if let Some(sender) = &progress_sender {
                    let _ = sender.send(percent);
                }
            },
        )?;
        Ok(())
    }
}

pub fn is_velopack_installed() -> bool {
    velopack::UpdateManager::new(velopack::sources::NoneSource {}, None, None).is_ok()
}

fn velopack_manager() -> Result<velopack::UpdateManager, String> {
    let feed_override = std::env::var("DIFF_VELOPACK_FEED_BASE")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty());
    let download_override = std::env::var("DIFF_VELOPACK_DOWNLOAD_BASE")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty());
    let public_key = configured_public_key().to_string();
    let source = match (feed_override, download_override) {
        (None, None) => SignedFeedSource::new(VELOPACK_FEED_BASE, public_key),
        (feed_base, download_base) => SignedFeedSource::with_download_base(
            feed_base.as_deref().unwrap_or(VELOPACK_FEED_BASE),
            download_base
                .as_deref()
                .unwrap_or("https://github.com/xKrysti4n/diff/releases/download"),
            public_key,
        ),
    };
    let explicit_channel = std::env::var("DIFF_UPDATE_CHANNEL")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let options = velopack::UpdateOptions {
        ExplicitChannel: explicit_channel,
        ..Default::default()
    };
    velopack::UpdateManager::new(source, Some(options), None)
        .map_err(|err| format!("Velopack update manager is unavailable: {err}"))
}

fn velopack_check_latest_sync() -> Result<Option<ReleaseInfo>, String> {
    let manager = velopack_manager()?;
    let update_check = manager
        .check_for_updates()
        .map_err(|err| format!("Velopack update check failed: {err}"))?;
    match update_check {
        velopack::UpdateCheck::RemoteIsEmpty | velopack::UpdateCheck::NoUpdateAvailable => Ok(None),
        velopack::UpdateCheck::UpdateAvailable(info) => {
            let info = *info;
            let target = info.TargetFullRelease.clone();
            let version = target.Version.clone();
            let notes = if target.NotesMarkdown.trim().is_empty() {
                None
            } else {
                Some(target.NotesMarkdown.clone())
            };
            let html_url = Some(format!(
                "https://github.com/{VELOPACK_REPO}/releases/tag/v{version}"
            ));
            let asset_name = Some(target.FileName.clone());
            {
                let mut guard = velopack_pending_cell()
                    .lock()
                    .map_err(|_| "Velopack pending update lock poisoned.".to_string())?;
                *guard = Some(info);
            }
            Ok(Some(ReleaseInfo {
                version,
                notes,
                html_url,
                download_url: Some("velopack://update".to_string()),
                signature_url: None,
                asset_name,
                is_installer: true,
            }))
        }
    }
}

fn velopack_download_pending<F: FnMut(u8) + Send>(mut on_progress: F) -> Result<(), String> {
    let info = {
        let existing = velopack_pending_cell()
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        match existing {
            Some(info) => info,
            None => {
                velopack_check_latest_sync()?;
                velopack_pending_cell()
                    .lock()
                    .ok()
                    .and_then(|guard| guard.clone())
                    .ok_or_else(|| "No Velopack update is available to download.".to_string())?
            }
        }
    };
    let manager = velopack_manager()?;
    let (tx, rx) = std::sync::mpsc::channel::<i16>();
    std::thread::scope(|scope| {
        let forward = scope.spawn(move || {
            while let Ok(percent) = rx.recv() {
                on_progress(percent.clamp(0, 100) as u8);
            }
        });
        let result = manager.download_updates(&info, Some(tx));
        let _ = forward.join();
        result.map_err(|err| format!("Velopack update download failed: {err}"))
    })
}

fn velopack_apply_pending() -> Result<(), String> {
    let asset = {
        let existing = velopack_pending_cell()
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|info| info.TargetFullRelease.clone()));
        match existing {
            Some(asset) => asset,
            None => {
                velopack_check_latest_sync()?;
                velopack_pending_cell()
                    .lock()
                    .ok()
                    .and_then(|guard| guard.as_ref().map(|info| info.TargetFullRelease.clone()))
                    .ok_or_else(|| "No Velopack update is pending.".to_string())?
            }
        }
    };
    let manager = velopack_manager()?;
    manager
        .wait_exit_then_apply_updates(asset.clone(), true, true, Vec::<String>::new())
        .map_err(|err| format!("Failed to launch Velopack updater: {err}"))?;
    info!(
        version = %asset.Version,
        "Launched Velopack updater; waiting for application exit"
    );
    Ok(())
}

#[cfg(windows)]
fn run_velopack_hook_powershell(script: &str) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let hook_dir = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let _ = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("DIFF_HOOK_DIR", &hook_dir)
        .env("DIFF_HOOK_PID", std::process::id().to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(windows)]
fn velopack_stop_companion_processes() {
    run_velopack_hook_powershell(
        r#"
$hookDir = $env:DIFF_HOOK_DIR
$selfPid = [int]$env:DIFF_HOOK_PID
if ($hookDir) {
    $prefix = $hookDir.TrimEnd('\') + '\'
    Get-Process -Name 'diff-desktop','diff-service','diff-overlay' -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.Id -eq $selfPid) { return }
        $path = $null
        try { $path = $_.Path } catch {}
        if ($path -and $path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) {
            try { Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue } catch {}
        }
    }
}
"#,
    );
}

#[cfg(windows)]
fn velopack_before_uninstall_hook() {
    velopack_stop_companion_processes();
    run_velopack_hook_powershell(
        r#"
$shimDir = Join-Path $env:LOCALAPPDATA 'diff\bin'
Remove-Item -LiteralPath (Join-Path $shimDir 'diff.cmd') -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath (Join-Path $shimDir 'diff-app.cmd') -Force -ErrorAction SilentlyContinue
if ((Test-Path -LiteralPath $shimDir) -and -not (Get-ChildItem -LiteralPath $shimDir -Force -ErrorAction SilentlyContinue)) {
    Remove-Item -LiteralPath $shimDir -Force -ErrorAction SilentlyContinue
}
try {
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    if ($key) {
        try {
            $rawPath = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
            if ($rawPath) {
                $kind = $key.GetValueKind('Path')
                $kept = @()
                $changed = $false
                foreach ($entry in ($rawPath -split ';')) {
                    if ([string]::IsNullOrWhiteSpace($entry)) { continue }
                    if ($entry.Trim().TrimEnd('\') -ieq $shimDir.TrimEnd('\')) { $changed = $true; continue }
                    $kept += $entry
                }
                if ($changed) {
                    $key.SetValue('Path', ($kept -join ';'), $kind)
                }
            }
        } finally {
            $key.Close()
        }
    }
} catch {}
"#,
    );
}

/// Initializes Velopack startup hooks. Must be called as the first statement in `main()`.
pub fn init_velopack() {
    #[cfg(windows)]
    let mut app = velopack::VelopackApp::build()
        .set_auto_apply_on_startup(false)
        .on_before_update_fast_callback(|_| {
            velopack_stop_companion_processes();
        })
        .on_before_uninstall_fast_callback(|_| {
            velopack_before_uninstall_hook();
        });
    #[cfg(not(windows))]
    let mut app = velopack::VelopackApp::build().set_auto_apply_on_startup(false);
    app.run();
}

/// Downloads an update package and its detached `.sig` file into `%TEMP%\diff-updates`,
/// verifies the Ed25519 signature and SHA-256 digest against the trusted public key,
/// and deletes any unverified/corrupted files immediately on failure.
pub async fn download_and_verify_update<F>(
    download_url: &str,
    signature_url: Option<&str>,
    asset_name: &str,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u8) + Send,
{
    if download_url.starts_with("velopack://") {
        let multi_thread = tokio::runtime::Handle::try_current()
            .map(|handle| {
                matches!(
                    handle.runtime_flavor(),
                    tokio::runtime::RuntimeFlavor::MultiThread
                )
            })
            .unwrap_or(false);
        if multi_thread {
            tokio::task::block_in_place(|| velopack_download_pending(on_progress))?;
        } else {
            velopack_download_pending(on_progress)?;
        }
        return Ok(PathBuf::from("velopack://pending"));
    }
    let mut on_progress = on_progress;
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

    // 1. Fetch & cryptographically verify detached signature metadata BEFORE downloading payload.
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
    let signed_meta = verify_signature_envelope_metadata(safe_name, &sig_bytes, trusted_key)?;

    // 2. Download the update payload into an isolated per-attempt staging directory.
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
    if let Some(content_len) = resp.content_length()
        && content_len != signed_meta.size
    {
        return Err(format!(
            "Update response size ({content_len} bytes) does not match signed metadata ({} bytes).",
            signed_meta.size
        ));
    }

    let total_len = Some(signed_meta.size);
    let stage_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let updates_dir = std::env::temp_dir()
        .join("diff-updates")
        .join(format!("stage-{}-{stage_id}", std::process::id()));
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updates directory: {e}"))?;

    let dest = updates_dir.join(safe_name);
    let tmp_dest = updates_dir.join(format!("{safe_name}.part"));

    let mut file = tokio::fs::File::create(&tmp_dest)
        .await
        .map_err(|e| format!("Failed to create temp update file: {e}"))?;

    let mut resp = resp;
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;

    while let Some(bytes) = resp.chunk().await.map_err(|e| {
        let _ = std::fs::remove_dir_all(&updates_dir);
        format!("Download interrupted: {e}")
    })? {
        downloaded = downloaded.saturating_add(bytes.len() as u64);
        if downloaded > signed_meta.size {
            drop(file);
            let _ = std::fs::remove_dir_all(&updates_dir);
            return Err(format!(
                "Downloaded update exceeded signed size limit ({} bytes); rejecting update.",
                signed_meta.size
            ));
        }
        if let Err(e) = file.write_all(&bytes).await {
            drop(file);
            let _ = std::fs::remove_dir_all(&updates_dir);
            return Err(format!("Failed to write update file: {e}"));
        }
        if let Some(total) = total_len
            && total > 0
        {
            let pct = ((downloaded.saturating_mul(100)) / total).min(99) as u8;
            if pct != last_pct {
                last_pct = pct;
                on_progress(pct);
            }
        }
    }

    if let Err(e) = file.flush().await {
        drop(file);
        let _ = std::fs::remove_dir_all(&updates_dir);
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
            let _ = std::fs::remove_dir_all(&updates_dir);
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

    let backup_ps = escape_ps_single_quoted(
        &install_dir
            .join(format!(".diff-rollback-{pid}"))
            .display()
            .to_string(),
    );

    let apply_body = if is_installer {
        format!(
            r#"$required = @('diff-desktop.exe', 'diff-service.exe', 'diff-overlay.exe')
$backedUp = $false
try {{
    # Snapshot current working binaries so a failed installer run can be rolled back cleanly.
    Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path '{backup_ps}' | Out-Null
    foreach ($bin in $required) {{
        $existing = Join-Path '{dir_ps}' $bin
        if (Test-Path -LiteralPath $existing) {{
            Copy-Item -LiteralPath $existing -Destination (Join-Path '{backup_ps}' $bin) -Force
        }}
    }}
    $backedUp = $true

    $proc = Start-Process -FilePath '{dl_ps}' -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', '/DIR="{dir_ps}"') -PassThru -Wait
    if ($proc.ExitCode -ne 0) {{
        throw "Installer exited with code $($proc.ExitCode)"
    }}
    foreach ($bin in $required) {{
        $installed = Join-Path '{dir_ps}' $bin
        if (-not (Test-Path -LiteralPath $installed) -or (Get-Item -LiteralPath $installed).Length -le 0) {{
            throw "Installer finished without valid $bin"
        }}
    }}
    Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
}} catch {{
    Set-Content -LiteralPath '{log_ps}' -Value "Installer update failed (rolled back): $($_.Exception.Message)" -Encoding UTF8 -ErrorAction SilentlyContinue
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
        format!(
            r#"$required = @('diff-desktop.exe', 'diff-service.exe', 'diff-overlay.exe')
$backedUp = $false
try {{
    Remove-Item -LiteralPath '{extract_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath '{backup_ps}' -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path '{extract_ps}' | Out-Null

    # Strictly inspect and extract only exact top-level expected binaries (guards against zip-slip and unexpected files).
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead('{dl_ps}')
    $staged = @{{}}
    try {{
        if ($zip.Entries.Count -ne $required.Count) {{
            throw "Portable update archive has unexpected entry count ($($zip.Entries.Count))"
        }}
        foreach ($entry in $zip.Entries) {{
            if ($entry.FullName -notmatch '^[A-Za-z0-9._-]+$' -or ($required -cnotcontains $entry.FullName)) {{
                throw "Portable update archive contains unexpected entry: $($entry.FullName)"
            }}
            if ($entry.Length -le 0) {{
                throw "Portable update archive contains empty binary: $($entry.FullName)"
            }}
            $outPath = Join-Path '{extract_ps}' $entry.FullName
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $outPath, $true)
            $staged[$entry.FullName] = $outPath
        }}
    }} finally {{
        $zip.Dispose()
    }}
    foreach ($bin in $required) {{
        if (-not $staged.ContainsKey($bin)) {{
            throw "Portable update archive is missing required binary: $bin"
        }}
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
    if is_velopack_installed() {
        return velopack_apply_pending();
    }
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to resolve install directory".to_string())?;
    let pid = std::process::id();

    let updates_dir = downloaded_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::temp_dir().join("diff-updates"));
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updater script dir: {e}"))?;
    let script_path = updates_dir.join(format!("apply-update-{pid}.ps1"));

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
    fn parses_default_pinned_minisign_public_key_and_handles_empty_env_override() {
        parse_verifying_key(DEFAULT_UPDATE_PUBLIC_KEY)
            .expect("default pinned minisign public key must parse cleanly");
        parse_verifying_key(configured_public_key())
            .expect("configured public key must always parse cleanly");

        // Missing, empty, and whitespace-only DIFF_UPDATE_PUBLIC_KEY must fall back to default.
        assert_eq!(
            resolve_configured_public_key(None),
            DEFAULT_UPDATE_PUBLIC_KEY
        );
        assert_eq!(
            resolve_configured_public_key(Some("")),
            DEFAULT_UPDATE_PUBLIC_KEY
        );
        assert_eq!(
            resolve_configured_public_key(Some("   \t\r\n  ")),
            DEFAULT_UPDATE_PUBLIC_KEY
        );
        assert_eq!(
            resolve_configured_public_key(Some("  custom-key  ")),
            "custom-key"
        );

        assert!(parse_verifying_key("").is_err());
        assert!(parse_verifying_key("   ").is_err());
        assert!(parse_verifying_key("not-valid-base64!!!").is_err());
        // All-zero 32-byte key must be rejected.
        assert!(parse_verifying_key(&BASE64.encode([0u8; 32])).is_err());
    }

    #[test]
    fn signing_key_public_key_matching_detects_mismatch() {
        let key_a = Ed25519KeyPair::from_seed_unchecked(&[11u8; 32]).unwrap();
        let key_b = Ed25519KeyPair::from_seed_unchecked(&[22u8; 32]).unwrap();
        let pub_a = signing_key_public_base64(&key_a);
        let pub_b = signing_key_public_base64(&key_b);

        verify_signing_key_matches_public_key(&key_a, &pub_a)
            .expect("matching keypair must verify");
        assert!(verify_signing_key_matches_public_key(&key_a, &pub_b).is_err());
        assert!(verify_signing_key_matches_public_key(&key_a, DEFAULT_UPDATE_PUBLIC_KEY).is_err());
    }

    #[test]
    fn signed_update_verification_rejects_all_tamper_and_metadata_attacks() {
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

        // 2. Missing / empty signature or invalid JSON metadata is rejected.
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", b"", &pub_b64).is_err()
        );
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", b"{bad-json", &pub_b64)
                .is_err()
        );

        // 3. Unsupported signature version or algorithm is rejected.
        let mut bad_ver = sig.clone();
        bad_ver.version = 2;
        assert!(
            verify_signature_envelope_metadata(
                "diff-0.3.0-setup.exe",
                &serde_json::to_vec(&bad_ver).unwrap(),
                &pub_b64
            )
            .is_err()
        );
        let mut bad_alg = sig.clone();
        bad_alg.algorithm = "sha256-only".into();
        assert!(
            verify_signature_envelope_metadata(
                "diff-0.3.0-setup.exe",
                &serde_json::to_vec(&bad_alg).unwrap(),
                &pub_b64
            )
            .is_err()
        );

        // 4. Oversized declared size is rejected before downloading.
        let mut huge = sig.clone();
        huge.size = MAX_UPDATE_ARCHIVE_BYTES + 1;
        assert!(
            verify_signature_envelope_metadata(
                "diff-0.3.0-setup.exe",
                &serde_json::to_vec(&huge).unwrap(),
                &pub_b64
            )
            .is_err()
        );

        // 5. Wrong public key is rejected.
        let other_key = Ed25519KeyPair::from_seed_unchecked(&[9u8; 32]).unwrap();
        let other_pub = BASE64.encode(other_key.public_key().as_ref());
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &other_pub)
                .is_err()
        );

        // 6. Renamed/substituted or path-traversal filename is rejected.
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.1-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );
        assert!(
            verify_artifact_signature(&artifact, "../diff-0.3.0-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );

        // 7. Truncated download is rejected.
        std::fs::write(&artifact, b"synthetic-signed-").unwrap();
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );

        // 8. Modified artifact bytes are rejected (even with identical length!).
        std::fs::write(&artifact, b"synthetic-TAMPER-installer-payload-v1").unwrap();
        assert!(
            verify_artifact_signature(&artifact, "diff-0.3.0-setup.exe", &sig_json, &pub_b64)
                .is_err()
        );

        // 9. Corrupted signature bytes are rejected.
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
    fn installer_rollback_preserves_working_installation_on_failed_installer() {
        let root = test_temp_dir("inst-rollback");
        let install_dir = root.join("install");
        let updates_dir = root.join("updates");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::create_dir_all(&updates_dir).unwrap();

        let desktop = install_dir.join("diff-desktop.exe");
        let service = install_dir.join("diff-service.exe");
        let overlay = install_dir.join("diff-overlay.exe");
        std::fs::write(&desktop, b"working-desktop-v1").unwrap();
        std::fs::write(&service, b"working-service-v1").unwrap();
        std::fs::write(&overlay, b"working-overlay-v1").unwrap();

        // Synthetic failing installer script (.cmd) that deletes diff-desktop.exe and exits 1.
        let failing_installer = updates_dir.join("failing-setup.cmd");
        std::fs::write(
            &failing_installer,
            format!(
                "@echo off\r\ndel /f /q \"{}\"\r\nexit /b 1\r\n",
                desktop.display()
            ),
        )
        .unwrap();

        let dummy_relaunch = root.join("never-exists.exe");
        let script = build_self_update_script(
            999_998,
            &failing_installer,
            &install_dir,
            &dummy_relaunch,
            &updates_dir,
            true,
        );
        let script_path = updates_dir.join("test-inst-rollback.ps1");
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
            .expect("run installer rollback script");
        assert!(status.success());

        assert_eq!(std::fs::read(&desktop).unwrap(), b"working-desktop-v1");
        assert_eq!(std::fs::read(&service).unwrap(), b"working-service-v1");
        assert_eq!(std::fs::read(&overlay).unwrap(), b"working-overlay-v1");
        assert!(updates_dir.join("last-update-error.log").exists());

        let _ = std::fs::remove_dir_all(&root);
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

    #[test]
    fn signed_velopack_feed_bytes_verify_and_reject_tamper() {
        let signing_key = Ed25519KeyPair::from_seed_unchecked(&[9u8; 32]).unwrap();
        let pub_b64 = signing_key_public_base64(&signing_key);
        let dir = test_temp_dir("feed");
        let feed_path = dir.join("releases.win.json");
        let feed = br#"{"Assets":[]}"#;
        std::fs::write(&feed_path, feed).unwrap();
        let envelope = sign_artifact(&feed_path, "releases.win.json", &signing_key).unwrap();
        let sig_json = serde_json::to_vec(&envelope).unwrap();

        let verified = verify_signed_bytes("releases.win.json", feed, &sig_json, &pub_b64)
            .expect("signed feed bytes must verify");
        assert_eq!(verified.file, "releases.win.json");
        assert!(verify_signed_bytes("releases.win.json", b"{}", &sig_json, &pub_b64).is_err());
        assert!(verify_signed_bytes("releases.win.json", feed, b"", &pub_b64).is_err());
        let mut tampered = feed.to_vec();
        tampered[0] = b'X';
        assert!(verify_signed_bytes("releases.win.json", &tampered, &sig_json, &pub_b64).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn spawn_feed_server(
        feed: Vec<u8>,
        sig: Vec<u8>,
        package: Vec<u8>,
        expected_requests: usize,
    ) -> (String, String, std::thread::JoinHandle<()>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming().take(expected_requests) {
                let Ok(mut stream) = stream else { continue };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let body: &[u8] = if path == "/releases.win.json" {
                    &feed
                } else if path == "/releases.win.json.sig" {
                    &sig
                } else if path == "/download/v0.0.10/diff-companion-0.0.10-full.nupkg" {
                    &package
                } else {
                    b"not found"
                };
                let status = if body == b"not found" {
                    "404 Not Found"
                } else {
                    "200 OK"
                };
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        (
            format!("http://{addr}"),
            format!("http://{addr}/download"),
            handle,
        )
    }

    #[test]
    fn signed_velopack_feed_source_and_update_manager_download() {
        let signing_key = Ed25519KeyPair::from_seed_unchecked(&[10u8; 32]).unwrap();
        let pub_b64 = signing_key_public_base64(&signing_key);
        let package = b"synthetic-velopack-nupkg-bytes".to_vec();
        let sha256 = {
            let mut ctx = Sha256Context::new(&SHA256);
            ctx.update(&package);
            hex_encode_lower(ctx.finish().as_ref())
        };
        let feed = format!(
            r#"{{"Assets":[{{"PackageId":"diff-companion","Version":"0.0.10","Type":"Full","FileName":"diff-companion-0.0.10-full.nupkg","SHA1":"","SHA256":"{sha256}","Size":{}}}]}}"#,
            package.len()
        )
        .into_bytes();
        let dir = test_temp_dir("velopack-feed");
        let feed_path = dir.join("releases.win.json");
        std::fs::write(&feed_path, &feed).unwrap();
        let sig = sign_artifact(&feed_path, "releases.win.json", &signing_key).unwrap();
        let sig_bytes = serde_json::to_vec(&sig).unwrap();

        let (feed_base, download_base, server) =
            spawn_feed_server(feed.clone(), sig_bytes.clone(), package.clone(), 3);
        let root = dir.join("install");
        let current = root.join("current");
        let packages = root.join("packages");
        std::fs::create_dir_all(&current).unwrap();
        std::fs::create_dir_all(&packages).unwrap();
        let manifest_xml = r#"<?xml version="1.0" encoding="utf-8"?><package xmlns="http://schemas.microsoft.com/packaging/2010/07/nuspec.xsd"><metadata><id>diff-companion</id><title>diff</title><description>diff</description><authors>diff contributors</authors><version>0.0.9</version><channel>win</channel><mainExe>diff-desktop.exe</mainExe><os>win</os><rid>win</rid></metadata></package>"#;
        std::fs::write(current.join("sq.version"), manifest_xml).unwrap();
        std::fs::write(root.join("Update.exe"), b"stub").unwrap();
        let locator = velopack::locator::VelopackLocatorConfig {
            RootAppDir: root.clone(),
            UpdateExePath: root.join("Update.exe"),
            PackagesDir: packages.clone(),
            ManifestPath: current.join("sq.version"),
            CurrentBinaryDir: current.clone(),
            IsPortable: false,
        };
        let source =
            SignedFeedSource::with_download_base(&feed_base, &download_base, pub_b64.clone());
        let manager = velopack::UpdateManager::new(
            source,
            Some(velopack::UpdateOptions {
                ExplicitChannel: Some("win".into()),
                ..Default::default()
            }),
            Some(locator.clone()),
        )
        .unwrap();
        let check = manager.check_for_updates().unwrap();
        let velopack::UpdateCheck::UpdateAvailable(info) = check else {
            panic!("expected an available update from the signed feed");
        };
        assert_eq!(info.TargetFullRelease.Version, "0.0.10");
        manager.download_updates(&info, None).unwrap();
        let downloaded = packages.join("diff-companion-0.0.10-full.nupkg");
        assert_eq!(std::fs::read(&downloaded).unwrap(), package);
        server.join().unwrap();

        // A feed modified after signing (same old .sig) must be rejected before parsing.
        let mut tampered_feed = feed.clone();
        tampered_feed.extend_from_slice(b" ");
        let (bad_feed_base, bad_download_base, bad_server) =
            spawn_feed_server(tampered_feed, sig_bytes, package, 2);
        let bad_source =
            SignedFeedSource::with_download_base(&bad_feed_base, &bad_download_base, pub_b64);
        let bad_manager = velopack::UpdateManager::new(bad_source, None, Some(locator)).unwrap();
        assert!(bad_manager.check_for_updates().is_err());
        bad_server.join().unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }
}
