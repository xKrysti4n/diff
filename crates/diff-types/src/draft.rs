use serde::{Deserialize, Serialize};

use crate::{ChampionId, GameMode, Role};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftSessionPhase {
    #[default]
    Unknown,
    Planning,
    Banning,
    Picking,
    Finalization,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftSlot {
    pub cell_id: u32,
    pub champion_id: Option<ChampionId>,
    pub assigned_role: Option<Role>,
    pub is_local_player: bool,
    pub completed: bool,
    #[serde(default)]
    pub is_acting: bool,
    #[serde(default)]
    pub is_hovering: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DamageProfile {
    pub physical_pct: f32,
    pub magic_pct: f32,
    pub true_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftRecommendation {
    pub champion_id: ChampionId,
    pub score: f32,
    pub predicted_win_rate: f32,
    pub in_champion_pool: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftState {
    pub mode: GameMode,
    pub allies: Vec<DraftSlot>,
    pub enemies: Vec<DraftSlot>,
    pub ally_bans: Vec<ChampionId>,
    pub enemy_bans: Vec<ChampionId>,
    #[serde(default)]
    pub bench_champions: Vec<ChampionId>,
    pub local_champion: Option<ChampionId>,
    pub win_probability: Option<f32>,
    pub ally_damage: Option<DamageProfile>,
    pub recommendations: Vec<DraftRecommendation>,
    #[serde(default)]
    pub session_phase: DraftSessionPhase,
    #[serde(default)]
    pub local_action_id: Option<i64>,
    #[serde(default)]
    pub local_action_type: Option<String>,
    #[serde(default)]
    pub local_action_in_progress: bool,
    #[serde(default)]
    pub phase_time_left_ms: Option<i64>,
}
