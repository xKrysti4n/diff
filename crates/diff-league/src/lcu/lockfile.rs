use std::path::{Path, PathBuf};

use crate::LeagueError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockfileInfo {
    pub process_name: String,
    pub pid: u32,
    pub port: u16,
    pub password: String,
    pub protocol: String,
    pub path: PathBuf,
}

impl LockfileInfo {
    pub fn base_url(&self) -> String {
        format!("{}://127.0.0.1:{}", self.protocol, self.port)
    }

    pub fn ws_url(&self) -> String {
        let scheme = if self.protocol == "https" { "wss" } else { "ws" };
        format!("{scheme}://127.0.0.1:{}/", self.port)
    }

    pub fn basic_auth_header(&self) -> String {
        use base64::Engine;
        let encoded =
            base64::engine::general_purpose::STANDARD.encode(format!("riot:{}", self.password));
        format!("Basic {encoded}")
    }
}

pub fn parse_lockfile(content: &str, path: PathBuf) -> Result<LockfileInfo, LeagueError> {
    let trimmed = content.trim();
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 5 {
        return Err(LeagueError::InvalidLockfile(format!(
            "expected 5 colon-separated fields, got {}",
            parts.len()
        )));
    }

    let pid = parts[1]
        .parse::<u32>()
        .map_err(|_| LeagueError::InvalidLockfile(format!("invalid pid: {}", parts[1])))?;
    let port = parts[2]
        .parse::<u16>()
        .map_err(|_| LeagueError::InvalidLockfile(format!("invalid port: {}", parts[2])))?;

    Ok(LockfileInfo {
        process_name: parts[0].to_string(),
        pid,
        port,
        password: parts[3].to_string(),
        protocol: parts[4].to_string(),
        path,
    })
}

/// Discover the League Client lockfile using documented installation paths and optional env override.
pub fn find_lockfile() -> Option<LockfileInfo> {
    for candidate in candidate_lockfile_paths() {
        if candidate.is_file() {
            if let Ok(content) = std::fs::read_to_string(&candidate) {
                if let Ok(info) = parse_lockfile(&content, candidate) {
                    return Some(info);
                }
            }
        }
    }
    None
}

pub fn candidate_lockfile_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Ok(custom) = std::env::var("DIFF_LCU_LOCKFILE") {
        if !custom.trim().is_empty() {
            paths.push(PathBuf::from(custom));
        }
    }

    // Check Riot's official product_settings / RiotClientInstalls.json metadata if present
    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        let installs = PathBuf::from(&program_data)
            .join("Riot Games")
            .join("RiotClientInstalls.json");
        if let Ok(raw) = std::fs::read_to_string(&installs) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                for key in ["rc_live", "rc_default", "rc_beta"] {
                    if let Some(rc_path) = val.get(key).and_then(|v| v.as_str()) {
                        if let Some(riot_root) = Path::new(rc_path).parent().and_then(|p| p.parent())
                        {
                            paths.push(riot_root.join("League of Legends").join("lockfile"));
                        }
                    }
                }
            }
        }
    }

    // Standard Windows install roots
    for drive in ["C", "D", "E", "F", "G"] {
        paths.push(PathBuf::from(format!(
            r"{drive}:\Riot Games\League of Legends\lockfile"
        )));
        paths.push(PathBuf::from(format!(
            r"{drive}:\Program Files\Riot Games\League of Legends\lockfile"
        )));
        paths.push(PathBuf::from(format!(
            r"{drive}:\Program Files (x86)\Riot Games\League of Legends\lockfile"
        )));
    }

    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_lcu_lockfile() {
        let info = parse_lockfile(
            "LeagueClient:12345:54321:secret-token-xyz:https",
            PathBuf::from("C:/Riot Games/League of Legends/lockfile"),
        )
        .expect("valid lockfile");

        assert_eq!(info.process_name, "LeagueClient");
        assert_eq!(info.pid, 12345);
        assert_eq!(info.port, 54321);
        assert_eq!(info.password, "secret-token-xyz");
        assert_eq!(info.protocol, "https");
        assert_eq!(info.base_url(), "https://127.0.0.1:54321");
        assert_eq!(info.ws_url(), "wss://127.0.0.1:54321/");
        assert!(info.basic_auth_header().starts_with("Basic "));
    }

    #[test]
    fn rejects_malformed_lockfile() {
        assert!(parse_lockfile("broken:line", PathBuf::from("lockfile")).is_err());
    }
}
