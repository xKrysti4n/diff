use serde::{Deserialize, Serialize};

use crate::{ChampionId, GameMode, Role};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DraftSlot {
    pub cell_id: u32,
    pub champion_id: Option<ChampionId>,
    pub assigned_role: Option<Role>,
    pub is_local_player: bool,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DamageProfile {
    pub physical_pct: f32,
    pub magic_pct: f32,
    pub true_pct: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DraftRecommendation {
    pub champion_id: ChampionId,
    pub score: f32,
    pub predicted_win_rate: f32,
    pub in_champion_pool: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
}
