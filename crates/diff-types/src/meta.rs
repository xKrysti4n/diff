use std::collections::HashMap;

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
    #[serde(default)]
    pub counters: Vec<ChampionId>,
    #[serde(default)]
    pub trend: i8,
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
    pub verdict: Option<AugmentVerdict>,
    pub synergy_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpellPairStat {
    pub spells: [SummonerSpellId; 2],
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
}

fn default_stack_count() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ItemStack {
    pub item_id: ItemId,
    #[serde(default = "default_stack_count")]
    pub count: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ItemSetStat {
    pub items: Vec<ItemStack>,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    #[serde(default)]
    pub with_boots: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ItemSlotStat {
    /// `None` represents "No Boots" in the Boots slot.
    pub item_id: Option<ItemId>,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    /// Average purchase time in minutes (e.g. `11` for `11m`), if available.
    #[serde(default)]
    pub avg_time_min: Option<u8>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BuildAnalytics {
    #[serde(default)]
    pub total_games: u32,
    #[serde(default)]
    pub summoner_spells: Vec<SpellPairStat>,
    #[serde(default)]
    pub starting_sets: Vec<ItemSetStat>,
    #[serde(default)]
    pub early_items: Vec<ItemSlotStat>,
    #[serde(default)]
    pub core_sets: Vec<ItemSetStat>,
    #[serde(default)]
    pub boots: Vec<ItemSlotStat>,
    #[serde(default)]
    pub item_1: Vec<ItemSlotStat>,
    #[serde(default)]
    pub item_2: Vec<ItemSlotStat>,
    #[serde(default)]
    pub item_3: Vec<ItemSlotStat>,
    #[serde(default)]
    pub item_4: Vec<ItemSlotStat>,
    #[serde(default)]
    pub item_5: Vec<ItemSlotStat>,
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
    #[serde(default)]
    pub analytics: BuildAnalytics,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaSnapshot {
    #[serde(default)]
    pub patch: String,
    #[serde(default)]
    pub total_matches: u32,
    #[serde(default)]
    pub tier_lists: HashMap<GameMode, Vec<TierListEntry>>,
    #[serde(default)]
    pub builds: HashMap<String, ChampionBuild>,
    #[serde(default)]
    pub global_augments: Vec<AugmentRecommendation>,
}

pub fn build_key(mode: GameMode, champion_id: ChampionId, role: Option<Role>) -> String {
    let r = role.map(|r| format!("{r:?}")).unwrap_or_else(|| "Any".into());
    format!("{mode:?}:{}:{r}", champion_id.0)
}
