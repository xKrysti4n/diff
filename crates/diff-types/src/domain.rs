use serde::{Deserialize, Serialize};

use crate::ChampionId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum GameMode {
    RankedSolo,
    Aram,
    AramMayhem,
    Arena,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Top,
    Jungle,
    Mid,
    Adc,
    Support,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum RankTier {
    All,
    EmeraldPlus,
    DiamondPlus,
    MasterPlus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum AugmentRarity {
    Silver,
    Gold,
    Prismatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum SkillKey {
    Q,
    W,
    E,
    R,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum FeedbackCategory {
    Bug,
    Feature,
    Ui,
    Data,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UserConfig {
    pub schema_version: u32,
    pub preferred_mode: GameMode,
    pub mock_mode: bool,
    pub auto_import_runes: bool,
    pub auto_import_spells: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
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
            mock_mode: true,
            auto_import_runes: true,
            auto_import_spells: false,
            minimize_to_tray: true,
            auto_update: true,
            favorite_champions: vec![ChampionId(103), ChampionId(266), ChampionId(222)],
            meta_server_url: None,
            feedback_webhook_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
