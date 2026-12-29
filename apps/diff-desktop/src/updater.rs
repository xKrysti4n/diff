use std::path::{Path, PathBuf};

use tokio::io::AsyncWriteExt;
use tracing::info;

pub const GITHUB_RELEASES_LATEST_URL: &str =
    "https://github.com/xKrysti4n/diff/releases/latest";
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/xKrysti4n/diff/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub notes: Option<String>,
    pub html_url: Option<String>,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub is_installer: bool,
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

/// Primary rate-limit-free check via `github.com/.../releases/latest` redirect.
/// Never hits `api.github.com` (which rate-limits unauthenticated IPs to 60 req/hr with HTTP 403).
async fn check_latest_via_redirect(client: &reqwest::Client) -> Result<Option<ReleaseInfo>, String> {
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
    let setup_url = format!(
        "https://github.com/xKrysti4n/diff/releases/download/{raw_tag}/{setup_name}"
    );
    let portable_name = format!("diff-{version}-windows-x86_64-portable.zip");
    let portable_url = format!(
        "https://github.com/xKrysti4n/diff/releases/download/{raw_tag}/{portable_name}"
    );

    // Verify which release asset exists (HEAD follows GitHub's CDN redirect without downloading the file).
    let (asset_name, download_url, is_installer) =
        if client.head(&setup_url).send().await.map(|r| r.status().is_success()).unwrap_or(false) {
            (Some(setup_name), Some(setup_url), true)
        } else if client
            .head(&portable_url)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
        {
            (Some(portable_name), Some(portable_url), false)
        } else {
            // Release might still be uploading assets; don't claim an installable asset yet.
            (None, None, false)
        };

    Ok(Some(ReleaseInfo {
        version,
        notes: None,
        html_url: Some(loc),
        download_url,
        asset_name,
        is_installer,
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
            let lower = name.to_ascii_lowercase();
            if lower.ends_with("-setup.exe") && !lower.contains("debug") {
                setup_asset = Some((name.to_string(), url.to_string()));
            } else if lower.ends_with(".zip") && lower.contains("windows") {
                portable_asset = Some((name.to_string(), url.to_string()));
            }
        }
    }

    // Prefer installer when running from an installed folder (or when no portable zip exists).
    let installed = is_installed_deployment();
    let (asset_name, download_url, is_installer) = if installed {
        if let Some((name, url)) = setup_asset.or(portable_asset) {
            let is_inst = name.to_ascii_lowercase().ends_with(".exe");
            (Some(name), Some(url), is_inst)
        } else {
            (None, None, false)
        }
    } else if let Some((name, url)) = setup_asset {
        (Some(name), Some(url), true)
    } else if let Some((name, url)) = portable_asset {
        (Some(name), Some(url), false)
    } else {
        (None, None, false)
    };

    Ok(Some(ReleaseInfo {
        version: tag.to_string(),
        notes,
        html_url,
        download_url,
        asset_name,
        is_installer,
    }))
}

pub async fn download_update<F>(
    download_url: &str,
    asset_name: &str,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(u8) + Send,
{
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .user_agent(format!("diff-desktop/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Failed to initialize download client: {e}"))?;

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

    let safe_name = Path::new(asset_name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("diff-update.exe");
    let dest = updates_dir.join(safe_name);
    let tmp_dest = updates_dir.join(format!("{safe_name}.part"));

    let mut file = tokio::fs::File::create(&tmp_dest)
        .await
        .map_err(|e| format!("Failed to create temp update file: {e}"))?;

    let mut resp = resp;
    let mut downloaded: u64 = 0;
    let mut last_pct: u8 = 0;

    while let Some(bytes) = resp
        .chunk()
        .await
        .map_err(|e| format!("Download interrupted: {e}"))?
    {
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Failed to write update file: {e}"))?;
        downloaded += bytes.len() as u64;
        if let Some(total) = total_len {
            if total > 0 {
                let pct = ((downloaded.saturating_mul(100)) / total).min(100) as u8;
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush update file: {e}"))?;
    drop(file);

    if dest.exists() {
        let _ = std::fs::remove_file(&dest);
    }
    std::fs::rename(&tmp_dest, &dest)
        .map_err(|e| format!("Failed to finalize update file: {e}"))?;

    on_progress(100);
    info!(path = %dest.display(), bytes = downloaded, "Downloaded diff update");
    Ok(dest)
}

#[cfg(windows)]
fn escape_ps_single_quoted(s: &str) -> String {
    s.replace('\'', "''")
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

    let dl_ps = escape_ps_single_quoted(&downloaded_path.display().to_string());
    let dir_ps = escape_ps_single_quoted(&install_dir.display().to_string());
    let exe_ps = escape_ps_single_quoted(&current_exe.display().to_string());

    let apply_body = if is_installer {
        format!(
            r#"$proc = Start-Process -FilePath '{dl_ps}' -ArgumentList @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', '/DIR={dir_ps}') -PassThru -Wait
Start-Sleep -Milliseconds 400
if (Test-Path '{exe_ps}') {{
    Start-Process -FilePath '{exe_ps}'
}}
Remove-Item -Force -ErrorAction SilentlyContinue '{dl_ps}'
"#
        )
    } else {
        let extract_ps = escape_ps_single_quoted(
            &updates_dir.join("extracted").display().to_string(),
        );
        format!(
            r#"Remove-Item -Recurse -Force -ErrorAction SilentlyContinue '{extract_ps}'
Expand-Archive -Path '{dl_ps}' -DestinationPath '{extract_ps}' -Force
Get-ChildItem -Path '{extract_ps}' -Recurse -File | ForEach-Object {{
    Copy-Item -Path $_.FullName -Destination (Join-Path '{dir_ps}' $_.Name) -Force
}}
if (Test-Path '{exe_ps}') {{
    Start-Process -FilePath '{exe_ps}'
}}
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue '{extract_ps}'
Remove-Item -Force -ErrorAction SilentlyContinue '{dl_ps}'
"#
        )
    };

    let script = format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$targetPid = {pid}
for ($i = 0; $i -lt 150; $i++) {{
    if (-not (Get-Process -Id $targetPid -ErrorAction SilentlyContinue)) {{
        break
    }}
    Start-Sleep -Milliseconds 100
}}
Get-Process -Name 'diff-overlay' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 200
{apply_body}
"#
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
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("v0.2.1", "0.2.0"));
        assert!(is_newer_version("0.3.0", "0.2.9"));
        assert!(is_newer_version("1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.1.9", "0.2.0"));
        assert!(!is_newer_version("v0.2.0-beta.1", "0.2.0"));
    }
}
