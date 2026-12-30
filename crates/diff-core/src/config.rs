use std::path::PathBuf;

use diff_types::UserConfig;
use tracing::{info, warn};

use crate::CoreError;

pub fn app_data_dir() -> PathBuf {
    if let Some(base) = directories::BaseDirs::new() {
        return base.data_local_dir().join("diff");
    }
    PathBuf::from(".diff-data")
}

#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new() -> Self {
        Self::with_path(app_data_dir().join("config.json"))
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> UserConfig {
        match std::fs::read_to_string(&self.path) {
            Ok(raw) => match serde_json::from_str::<UserConfig>(&raw) {
                Ok(cfg) => cfg,
                Err(err) => {
                    warn!(error = %err, "Failed to parse config.json, falling back to defaults");
                    UserConfig::default()
                }
            },
            Err(_) => UserConfig::default(),
        }
    }

    pub fn save(&self, config: &UserConfig) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(config)?;
        std::fs::write(&self.path, body)?;
        info!(path = %self.path.display(), "Saved user config");
        Ok(())
    }
}

impl Default for ConfigStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_meta_server_url_defaults_to_hosted_server() {
        let mut cfg = UserConfig::default();
        assert_eq!(cfg.effective_meta_server_url(), "https://getdiff.pages.dev");
        cfg.meta_server_url = Some("  ".into());
        assert_eq!(cfg.effective_meta_server_url(), "https://getdiff.pages.dev");
        cfg.meta_server_url = Some("http://127.0.0.1:3080".into());
        assert_eq!(cfg.effective_meta_server_url(), "http://127.0.0.1:3080");
    }
}
