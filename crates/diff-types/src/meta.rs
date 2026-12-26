use serde::{Deserialize, Serialize};

use crate::{
    AugmentId, AugmentRarity, ChampionId, GameMode, ItemId, RankTier, Role, RuneId, SkillKey,
    SummonerSpellId, Tier,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TierListFilter {
    pub mode: GameMode,
    pub role: Option<Role>,
    pub rank: RankTier,
    pub search: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct TierListEntry {
    pub champion_id: ChampionId,
    pub role: Option<Role>,
    pub tier: Tier,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub ban_rate: f32,
    pub matches: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RunePageSetup {
    pub name: String,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub selected_perk_ids: Vec<RuneId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ItemBuildPath {
    pub starter: Vec<ItemId>,
    pub boots: Vec<ItemId>,
    pub core: Vec<ItemId>,
    pub situational: Vec<ItemId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MatchupEntry {
    pub opponent_id: ChampionId,
    pub win_rate: f32,
    pub delta: f32,
    pub matches: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum AugmentVerdict {
    BestPick,
    Pickable,
    Reroll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AugmentRecommendation {
    pub augment_id: AugmentId,
    pub rarity: AugmentRarity,
    pub tier: Tier,
    pub win_rate: f32,
    pub pick_rate: f32,
    #[serde(default)]
    pub delta_pp: f32,
    #[serde(default)]
    pub rarity_rank: u32,
    #[serde(default)]
    pub rarity_total: u32,
    #[serde(default)]
    pub games: u32,
    #[serde(default)]
    pub verdict: Option<AugmentVerdict>,
    pub synergy_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChampionBuild {
    pub champion_id: ChampionId,
    pub mode: GameMode,
    pub role: Option<Role>,
    pub patch: String,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub runes: RunePageSetup,
    pub summoner_spells: [SummonerSpellId; 2],
    pub skill_order: Vec<SkillKey>,
    pub items: ItemBuildPath,
    pub matchups: Vec<MatchupEntry>,
    pub augments: Vec<AugmentRecommendation>,
}
