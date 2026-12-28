use serde::{Deserialize, Serialize};

use crate::{AugmentId, ChampionId, DraftState, GameMode, ItemId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum AppPhase {
    #[default]
    Disconnected,
    Lobby,
    ChampSelect,
    InGame,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LiveGameState {
    pub champion_id: ChampionId,
    pub mode: GameMode,
    pub game_time_secs: f32,
    pub level: u8,
    pub current_items: Vec<ItemId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StateSnapshot {
    pub patch: String,
    pub phase: AppPhase,
    pub mock_mode: bool,
    pub draft: Option<DraftState>,
    pub live_game: Option<LiveGameState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum AppEvent {
    ClientConnectionChanged { connected: bool },
    PhaseChanged { phase: AppPhase },
    DraftUpdated(DraftState),
    LiveGameTick(LiveGameState),
    AugmentOptionsDetected { options: Vec<AugmentId> },
    RunesImported {
        champion_id: ChampionId,
        success: bool,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlayItemEntry {
    pub id: ItemId,
    pub name: String,
    pub gold: u32,
    pub owned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlayTopAugment {
    pub name: String,
    pub rarity: crate::AugmentRarity,
    pub win_rate: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlaySelectedAugment {
    pub id: AugmentId,
    pub name: String,
    pub rarity: crate::AugmentRarity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlayChampRankEntry {
    pub champion_id: ChampionId,
    pub name: String,
    pub tier: crate::Tier,
    pub win_rate: f32,
    pub rank: u32,
    pub total_champs: u32,
    pub is_local: bool,
    #[serde(default)]
    pub delta_vs_local_pp: f32,
    #[serde(default)]
    pub role_tag: Option<String>,
    #[serde(default)]
    pub top_augments: Vec<OverlayTopAugment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlayAugmentEntry {
    pub id: AugmentId,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub rarity: crate::AugmentRarity,
    pub tier: crate::Tier,
    pub win_rate: f32,
    #[serde(default)]
    pub pick_rate: f32,
    #[serde(default)]
    pub score: f32,
    #[serde(default)]
    pub delta_pp: f32,
    #[serde(default)]
    pub rarity_rank: u32,
    #[serde(default)]
    pub rarity_total: u32,
    #[serde(default)]
    pub games: u32,
    #[serde(default)]
    pub low_sample: bool,
    #[serde(default)]
    pub verdict: Option<crate::AugmentVerdict>,
    #[serde(default)]
    pub build_direction: Option<String>,
    #[serde(default)]
    pub combo_with: Vec<String>,
    pub synergy_note: Option<String>,
    pub detected_now: bool,
}

/// Self-contained, UI-ready snapshot pushed over `diff-ipc` to `diff-overlay`.
/// Keeps `diff-overlay` 100% free of business logic and network requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OverlayPayload {
    pub snapshot: StateSnapshot,
    pub champion_name: Option<String>,
    pub champion_win_rate: Option<f32>,
    pub skill_order: Vec<crate::SkillKey>,
    pub next_items: Vec<OverlayItemEntry>,
    pub augments: Vec<OverlayAugmentEntry>,
    #[serde(default)]
    pub champ_select_allies: Vec<OverlayChampRankEntry>,
    #[serde(default)]
    pub champ_select_bench: Vec<OverlayChampRankEntry>,
    #[serde(default)]
    pub team_damage_profile: Option<[f32; 3]>,
    #[serde(default)]
    pub comp_warnings: Vec<String>,
    #[serde(default)]
    pub selected_augments: Vec<OverlaySelectedAugment>,
    #[serde(default)]
    pub adaptive_build_augment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", content = "payload", rename_all = "camelCase")]
pub enum OverlayCommand {
    SyncState(StateSnapshot),
    SyncPayload(OverlayPayload),
    ToggleVisibility,
    ToggleClickThrough,
    FocusAugmentSearch,
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LcuStatus {
    pub connected: bool,
    pub port: Option<u16>,
    pub lockfile_path: Option<String>,
    pub phase: AppPhase,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FixtureSummary {
    pub id: String,
    pub name: String,
    pub mode: GameMode,
    pub phase: AppPhase,
    pub builtin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum MockScenario {
    Disconnected,
    RankedChampSelect,
    AramMayhemChampSelect,
    AramMayhemInGame,
}
