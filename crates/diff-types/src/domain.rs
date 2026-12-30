use serde::{Deserialize, Serialize};

use crate::ChampionId;

/// Public hosted meta backend serving the aggregated dataset from Cloudflare R2.
pub const DEFAULT_META_SERVER_URL: &str = "https://getdiff.pages.dev";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameMode {
    RankedSolo,
    Aram,
    AramMayhem,
    Arena,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Top,
    Jungle,
    Mid,
    Adc,
    Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    #[serde(rename = "S+")]
    SPlus,
    S,
    A,
    B,
    C,
    D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RankTier {
    All,
    EmeraldPlus,
    DiamondPlus,
    MasterPlus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AugmentRarity {
    Silver,
    Gold,
    Prismatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillKey {
    Q,
    W,
    E,
    R,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FeedbackCategory {
    Bug,
    Feature,
    Ui,
    Data,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackSubmission {
    pub category: FeedbackCategory,
    pub message: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub include_diagnostics: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserConfig {
    pub schema_version: u32,
    pub preferred_mode: GameMode,
    pub mock_mode: bool,
    pub auto_import_runes: bool,
    pub auto_import_spells: bool,
    #[serde(default = "default_true")]
    pub auto_import_build: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub close_ui_in_game: bool,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    pub favorite_champions: Vec<ChampionId>,
    #[serde(default)]
    pub meta_server_url: Option<String>,
    #[serde(default)]
    pub feedback_webhook_url: Option<String>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            preferred_mode: GameMode::RankedSolo,
            mock_mode: false,
            auto_import_runes: true,
            auto_import_spells: false,
            auto_import_build: true,
            minimize_to_tray: true,
            close_ui_in_game: false,
            auto_update: true,
            favorite_champions: vec![ChampionId(103), ChampionId(266), ChampionId(222)],
            meta_server_url: Some(DEFAULT_META_SERVER_URL.into()),
            feedback_webhook_url: None,
        }
    }
}

impl UserConfig {
    /// Returns the configured remote meta server, or the hosted default when unset/blank.
    pub fn effective_meta_server_url(&self) -> &str {
        self.meta_server_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .unwrap_or(DEFAULT_META_SERVER_URL)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStatus {
    pub patch: String,
    pub cache_dir: String,
    pub champions_count: u32,
    pub items_count: u32,
    pub runes_count: u32,
    pub augments_count: u32,
    pub loaded_from_network: bool,
}
