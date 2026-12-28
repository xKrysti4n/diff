use serde::{Deserialize, Serialize};

use crate::{AugmentId, AugmentRarity, ChampionId, ItemId, Role, RuneId, SummonerSpellId};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChampionSummary {
    pub id: ChampionId,
    pub key: String,
    pub name: String,
    pub title: String,
    pub tags: Vec<String>,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    pub id: ItemId,
    pub name: String,
    pub gold: u32,
    pub plaintext: String,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RuneInfo {
    pub id: RuneId,
    pub style_id: u32,
    pub name: String,
    pub short_desc: String,
    pub icon_url: String,
    pub is_keystone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SummonerSpellInfo {
    pub id: SummonerSpellId,
    pub key: String,
    pub name: String,
    pub icon_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AugmentInfo {
    pub id: AugmentId,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub description: String,
    pub rarity: AugmentRarity,
    pub icon_url: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RecommendedRuneEntry {
    pub champion_id: ChampionId,
    pub map_id: u32, // 11 = Summoner's Rift, 12 = ARAM / ARAM Mayhem
    pub position: String,
    pub is_default: bool,
    pub primary_style_id: u32,
    pub sub_style_id: u32,
    pub perk_ids: Vec<RuneId>,
    pub summoner_spell_ids: Vec<SummonerSpellId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChampionRoleRate {
    pub champion_id: ChampionId,
    pub role: Role,
    pub play_rate: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StaticCatalog {
    #[serde(default)]
    pub catalog_version: u32,
    pub patch: String,
    pub champions: Vec<ChampionSummary>,
    pub items: Vec<ItemInfo>,
    pub runes: Vec<RuneInfo>,
    pub summoner_spells: Vec<SummonerSpellInfo>,
    pub augments: Vec<AugmentInfo>,
    #[serde(default)]
    pub recommended_runes: Vec<RecommendedRuneEntry>,
    #[serde(default)]
    pub role_play_rates: Vec<ChampionRoleRate>,
}
