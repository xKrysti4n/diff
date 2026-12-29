//! Official public ARAM Mayhem build statistics (starting items, core trios,
//! boots, completed items and skill order), cached per champion.
//!
//! Data comes from the public game statistics endpoint used by the Chinese
//! client's Mayhem mode (`海克斯大乱斗`). Rates are shares of games; the
//! endpoint reports percentages without raw sample counts, so game counts in
//! the app are derived from the official share and the local champion sample.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use diff_types::{
    ChampionBuild, ItemId, ItemSetStat, ItemSlotStat, ItemStack, SkillKey, StaticCatalog,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::sync::RwLock;
use tracing::{info, warn};

const OFFICIAL_MAYHEM_URL: &str =
    "https://mlol.qt.qq.com/go/battle_info/odp_proxy/fuwen_hero_rank?championid=";
const REFERER: &str = "https://101.qq.com/";
const CACHE_FRESH: Duration = Duration::from_secs(12 * 60 * 60);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OfficialItemSet {
    pub items: Vec<u32>,
    /// Win rate in percent (0..100).
    pub win_rate: f32,
    /// Pick share of games in percent (0..100).
    pub pick_rate: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OfficialItemRate {
    pub item_id: u32,
    /// Win rate in percent (0..100).
    pub win_rate: f32,
    /// Pick share of games in percent (0..100).
    pub pick_rate: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MayhemOfficialBuild {
    pub champion_id: u32,
    #[serde(default)]
    pub date: String,
    /// Official recommended starting items (in endpoint order).
    #[serde(default)]
    pub starting_sets: Vec<OfficialItemSet>,
    /// Official ordered three-item core routes (in endpoint order).
    #[serde(default)]
    pub core_sets: Vec<OfficialItemSet>,
    /// Official boots ranking.
    #[serde(default)]
    pub boots: Vec<OfficialItemRate>,
    /// Finished items held in games.
    #[serde(default)]
    pub items: Vec<OfficialItemRate>,
    /// Complete six-item final sets (in endpoint order).
    #[serde(default)]
    pub full_builds: Vec<OfficialItemSet>,
    /// Official 18-level skill order (R at 6/11/16, remaining levels filled).
    #[serde(default)]
    pub skill_order: Vec<SkillKey>,
}

impl MayhemOfficialBuild {
    pub fn is_loaded(&self) -> bool {
        !self.starting_sets.is_empty()
            || !self.core_sets.is_empty()
            || !self.boots.is_empty()
            || !self.items.is_empty()
            || !self.skill_order.is_empty()
    }

    /// Replaces generic/fallback ARAM Mayhem items with real official data.
    /// `build.analytics.total_games` is the champion sample size from the
    /// active dataset; per-row game counts are derived from the official pick
    /// share so the UI's sample columns stay consistent with the rates.
    pub fn apply_to_build(&self, catalog: &StaticCatalog, build: &mut ChampionBuild) -> bool {
        let has_item_data = !self.starting_sets.is_empty()
            || !self.core_sets.is_empty()
            || !self.boots.is_empty()
            || !self.items.is_empty();
        if !has_item_data {
            return false;
        }
        let valid: HashSet<u32> = catalog.items.iter().map(|item| item.id.0).collect();
        let filter_items = |raw: &[u32], max: usize| -> Vec<ItemId> {
            let mut out = Vec::new();
            for &id in raw {
                if valid.contains(&id) && !out.contains(&ItemId(id)) && out.len() < max {
                    out.push(ItemId(id));
                }
            }
            out
        };
        let sample_games = build.analytics.total_games.max(1);
        let games = |pick_pct: f32| -> u32 {
            ((sample_games as f32) * (pick_pct / 100.0))
                .round()
                .max(1.0) as u32
        };

        // Item path keeps the official ranking order.
        let starter = self
            .starting_sets
            .iter()
            .find_map(|set| {
                let items = filter_items(&set.items, 4);
                (!items.is_empty()).then_some(items)
            })
            .unwrap_or_default();
        let core = self
            .core_sets
            .iter()
            .find_map(|set| {
                let items = filter_items(&set.items, 3);
                (!items.is_empty()).then_some(items)
            })
            .unwrap_or_default();
        let mut boots: Vec<ItemId> = Vec::new();
        for row in &self.boots {
            let id = ItemId(row.item_id);
            if valid.contains(&row.item_id) && !boots.contains(&id) {
                boots.push(id);
                if boots.len() >= 2 {
                    break;
                }
            }
        }
        let mut excluded: HashSet<u32> = HashSet::new();
        excluded.extend(core.iter().map(|id| id.0));
        excluded.extend(boots.iter().map(|id| id.0));
        let mut situational: Vec<ItemId> = Vec::new();
        for row in &self.items {
            if valid.contains(&row.item_id)
                && !excluded.contains(&row.item_id)
                && !situational.contains(&ItemId(row.item_id))
            {
                situational.push(ItemId(row.item_id));
                if situational.len() >= 5 {
                    break;
                }
            }
        }

        build.items.starter = starter;
        build.items.core = core;
        build.items.boots = boots;
        build.items.situational = situational;

        let build_sets = |sets: &[OfficialItemSet], limit: usize| -> Vec<ItemSetStat> {
            sets.iter()
                .filter_map(|row| {
                    let items = filter_items(&row.items, 4);
                    if items.is_empty() {
                        return None;
                    }
                    Some(ItemSetStat {
                        items: items
                            .into_iter()
                            .map(|item_id| ItemStack { item_id, count: 1 })
                            .collect(),
                        win_rate: round_one(row.win_rate),
                        pick_rate: round_one(row.pick_rate),
                        games: games(row.pick_rate),
                        with_boots: false,
                    })
                })
                .take(limit)
                .collect()
        };
        build.analytics.starting_sets = build_sets(&self.starting_sets, 8);
        build.analytics.core_sets = build_sets(&self.core_sets, 24);
        build.analytics.boots = self
            .boots
            .iter()
            .filter(|row| valid.contains(&row.item_id))
            .take(8)
            .map(|row| ItemSlotStat {
                item_id: Some(ItemId(row.item_id)),
                win_rate: round_one(row.win_rate),
                pick_rate: round_one(row.pick_rate),
                games: games(row.pick_rate),
                avg_time_min: None,
            })
            .collect();
        build.analytics.early_items.clear();
        build.analytics.item_1.clear();
        build.analytics.item_2.clear();
        build.analytics.item_3.clear();
        build.analytics.item_4.clear();
        build.analytics.item_5.clear();

        if self.skill_order.len() == 18 {
            build.skill_order = self.skill_order.clone();
        }
        true
    }
}

fn round_one(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

/// Parse one `fuwen_hero_rank` response into normalized official build data.
pub fn parse_champion_payload(champion_id: u32, payload: &Value) -> Option<MayhemOfficialBuild> {
    if !code_is_ok(payload.get("code")) {
        return None;
    }
    let inner = extract_inner(payload)?;
    let date = inner
        .get("dtstatdate")
        .and_then(|value| {
            value
                .as_str()
                .map(str::to_string)
                .or_else(|| value.as_u64().map(|v| v.to_string()))
        })
        .unwrap_or_default();

    let starting_sets = inner
        .get("itemout")
        .and_then(Value::as_str)
        .map(parse_starting_sets)
        .unwrap_or_default();
    let core_sets = inner
        .get("itemcore_json")
        .and_then(parse_embedded_object)
        .map(parse_core_sets)
        .unwrap_or_default();
    let boots = inner
        .get("itemshoes")
        .and_then(Value::as_str)
        .map(parse_boots)
        .unwrap_or_default();
    let items = inner
        .get("itemone_json")
        .and_then(parse_embedded_object)
        .map(parse_item_rates)
        .unwrap_or_default();
    let full_builds = inner
        .get("itemover_rec")
        .and_then(Value::as_str)
        .map(parse_full_builds)
        .unwrap_or_default();
    let skill_order = inner
        .get("skill_json")
        .and_then(parse_embedded_object)
        .and_then(|object| parse_skill_order(&object))
        .unwrap_or_default();

    Some(MayhemOfficialBuild {
        champion_id,
        date,
        starting_sets,
        core_sets,
        boots,
        items,
        full_builds,
        skill_order,
    })
}

fn code_is_ok(code: Option<&Value>) -> bool {
    match code {
        Some(Value::Number(n)) => n.as_i64() == Some(0),
        Some(Value::String(s)) => s.trim() == "0",
        _ => false,
    }
}

fn extract_inner(payload: &Value) -> Option<Map<String, Value>> {
    let fields = payload.get("data")?.get("_fieldValues")?.as_object()?;
    let mut merged = Map::new();
    for value in fields.values() {
        let parsed = match value {
            Value::String(text) => serde_json::from_str::<Value>(text).ok(),
            Value::Object(_) => Some(value.clone()),
            _ => None,
        };
        if let Some(Value::Object(object)) = parsed {
            for (key, value) in object {
                merged.entry(key).or_insert(value);
            }
        }
    }
    (!merged.is_empty()).then_some(merged)
}

fn parse_embedded_object(value: &Value) -> Option<Map<String, Value>> {
    match value {
        Value::String(text) => serde_json::from_str::<Map<String, Value>>(text).ok(),
        Value::Object(object) => Some(object.clone()),
        _ => None,
    }
}

fn sorted_numbered_values(object: &Map<String, Value>) -> Vec<Value> {
    let mut rows: Vec<(u64, Value)> = object
        .iter()
        .filter_map(|(key, value)| key.parse::<u64>().ok().map(|order| (order, value.clone())))
        .collect();
    rows.sort_by_key(|(order, _)| *order);
    rows.into_iter().map(|(_, value)| value).collect()
}

fn parse_u32_id(value: &Value) -> Option<u32> {
    match value {
        Value::String(s) => s.trim().parse::<u32>().ok(),
        Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        _ => None,
    }
}

fn parse_f32_flexible(value: Option<&Value>) -> Option<f32> {
    let value = value?;
    match value {
        Value::Number(n) => n.as_f64().map(|v| v as f32),
        Value::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
}

fn parse_percent_fraction(value: &str) -> Option<f32> {
    let fraction = value.trim().parse::<f32>().ok()?;
    (0.0..=1.0).contains(&fraction).then_some(fraction * 100.0)
}

fn parse_percent_basis_points(value: Option<&Value>) -> Option<f32> {
    let raw = parse_f32_flexible(value)?;
    // Tencent winrate/showrate fields are per 10000, so 4552 means 45.52%.
    (0.0..=10_000.0).contains(&raw).then_some(raw / 100.0)
}

fn parse_starting_sets(raw: &str) -> Vec<OfficialItemSet> {
    let mut out = Vec::new();
    for row in raw.split('#') {
        if row.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = row.split('$').collect();
        if fields.len() < 3 {
            continue;
        }
        let items: Vec<u32> = fields[0]
            .split(',')
            .filter_map(|token| token.trim().parse::<u32>().ok())
            .collect();
        if items.is_empty() {
            continue;
        }
        let Some(pick_rate) = parse_percent_fraction(fields[1]) else {
            continue;
        };
        let Some(win_rate) = parse_percent_fraction(fields[2]) else {
            continue;
        };
        out.push(OfficialItemSet {
            items,
            win_rate,
            pick_rate,
        });
    }
    out
}

fn parse_boots(raw: &str) -> Vec<OfficialItemRate> {
    let mut out = Vec::new();
    for row in raw.split('#') {
        if row.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = row.split('$').collect();
        if fields.len() < 3 {
            continue;
        }
        let Ok(item_id) = fields[0].trim().parse::<u32>() else {
            continue;
        };
        let Some(pick_rate) = parse_percent_fraction(fields[1]) else {
            continue;
        };
        let Some(win_rate) = parse_percent_fraction(fields[2]) else {
            continue;
        };
        out.push(OfficialItemRate {
            item_id,
            win_rate,
            pick_rate,
        });
    }
    out
}

fn parse_core_sets(object: Map<String, Value>) -> Vec<OfficialItemSet> {
    let mut out = Vec::new();
    for row in sorted_numbered_values(&object) {
        let Some(items_raw) = row.get("itemcore").and_then(Value::as_str) else {
            continue;
        };
        let items: Vec<u32> = items_raw
            .split('&')
            .filter_map(|token| token.trim().parse::<u32>().ok())
            .collect();
        if items.is_empty() {
            continue;
        }
        let Some(win_rate) = parse_percent_basis_points(row.get("winrate")) else {
            continue;
        };
        let Some(pick_rate) = parse_percent_basis_points(row.get("showrate")) else {
            continue;
        };
        out.push(OfficialItemSet {
            items,
            win_rate,
            pick_rate,
        });
    }
    out
}

fn parse_item_rates(object: Map<String, Value>) -> Vec<OfficialItemRate> {
    let mut out = Vec::new();
    for row in sorted_numbered_values(&object) {
        let Some(item_id) = row.get("itemone").and_then(parse_u32_id) else {
            continue;
        };
        let Some(win_rate) = parse_percent_basis_points(row.get("winrate")) else {
            continue;
        };
        let Some(pick_rate) = parse_percent_basis_points(row.get("showrate")) else {
            continue;
        };
        out.push(OfficialItemRate {
            item_id,
            win_rate,
            pick_rate,
        });
    }
    out
}

fn parse_full_builds(raw: &str) -> Vec<OfficialItemSet> {
    let mut out = Vec::new();
    for row in raw.split(';') {
        if row.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = row.split('_').collect();
        if fields.len() < 4 {
            continue;
        }
        let items: Vec<u32> = fields[1]
            .split(',')
            .filter_map(|token| token.trim().parse::<u32>().ok())
            .collect();
        if items.is_empty() {
            continue;
        }
        let Some(pick_rate) = parse_percent_fraction(fields[2]) else {
            continue;
        };
        let Some(win_rate) = parse_percent_fraction(fields[3]) else {
            continue;
        };
        out.push(OfficialItemSet {
            items,
            win_rate,
            pick_rate,
        });
    }
    out
}

fn parse_skill_order(object: &Map<String, Value>) -> Option<Vec<SkillKey>> {
    let row = sorted_numbered_values(object).into_iter().next()?;
    let max_order: Vec<SkillKey> = row
        .get("qwe")
        .and_then(Value::as_str)
        .map(parse_skill_sequence)
        .unwrap_or_default()
        .into_iter()
        .filter(|key| *key != SkillKey::R)
        .take(3)
        .collect();
    let max_order: [SkillKey; 3] = if max_order.len() >= 3 {
        [max_order[0], max_order[1], max_order[2]]
    } else {
        [SkillKey::Q, SkillKey::W, SkillKey::E]
    };
    let sequences = row.get("sks").and_then(Value::as_object);
    let sequence_raw = sequences
        .and_then(|map| {
            let mut entries: Vec<(u64, &Value)> = map
                .iter()
                .filter_map(|(key, value)| key.parse::<u64>().ok().map(|order| (order, value)))
                .collect();
            entries.sort_by_key(|(order, _)| *order);
            entries.into_iter().next().map(|(_, value)| value)
        })
        .and_then(|entry| entry.get("sk"))
        .and_then(Value::as_str);
    let basic = sequence_raw
        .map(parse_skill_sequence)
        .unwrap_or_default()
        .into_iter()
        .filter(|key| *key != SkillKey::R)
        .take(15)
        .collect::<Vec<_>>();
    Some(expand_skill_order(basic, max_order))
}

fn parse_skill_sequence(raw: &str) -> Vec<SkillKey> {
    raw.split('&')
        .filter_map(|token| match token.trim().parse::<u32>().ok()? {
            1 => Some(SkillKey::Q),
            2 => Some(SkillKey::W),
            3 => Some(SkillKey::E),
            4 => Some(SkillKey::R),
            _ => None,
        })
        .take(18)
        .collect()
}

fn expand_skill_order(mut basic: Vec<SkillKey>, max_order: [SkillKey; 3]) -> Vec<SkillKey> {
    basic.truncate(15);
    for key in max_order {
        let missing =
            5usize.saturating_sub(basic.iter().filter(|candidate| **candidate == key).count());
        for _ in 0..missing {
            if basic.len() < 15 {
                basic.push(key);
            }
        }
    }
    for key in [SkillKey::Q, SkillKey::W, SkillKey::E] {
        while basic.iter().filter(|candidate| **candidate == key).count() < 5 && basic.len() < 15 {
            basic.push(key);
        }
    }
    let mut out = Vec::with_capacity(18);
    let mut index = 0;
    for level in 1..=18 {
        if matches!(level, 6 | 11 | 16) {
            out.push(SkillKey::R);
        } else if let Some(&key) = basic.get(index) {
            out.push(key);
            index += 1;
        } else {
            out.push(SkillKey::Q);
        }
    }
    out
}

pub struct MayhemOfficialStore {
    cache_root: PathBuf,
    client: reqwest::Client,
    online: AtomicBool,
    refresh_requested: AtomicBool,
    memory: RwLock<HashMap<u32, MayhemOfficialBuild>>,
}

impl Default for MayhemOfficialStore {
    fn default() -> Self {
        Self::new()
    }
}

impl MayhemOfficialStore {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .user_agent("diff-companion/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            cache_root: crate::app_data_dir().join("cache").join("mayhem_official"),
            client,
            online: AtomicBool::new(true),
            refresh_requested: AtomicBool::new(false),
            memory: RwLock::new(HashMap::new()),
        }
    }

    pub fn set_online(&self, online: bool) {
        self.online.store(online, Ordering::Relaxed);
    }

    pub fn request_refresh(&self) {
        self.refresh_requested.store(true, Ordering::Relaxed);
    }

    pub async fn load_champion(&self, champion_id: u32) -> Option<MayhemOfficialBuild> {
        let force = self.refresh_requested.swap(false, Ordering::Relaxed);
        if !force {
            let memory = self.memory.read().await;
            if let Some(doc) = memory.get(&champion_id) {
                return Some(doc.clone());
            }
        }

        let cached = self.read_cache(champion_id);
        let fresh = cached.is_some()
            && self
                .cache_age(champion_id)
                .is_some_and(|age| age < CACHE_FRESH)
            && !force;
        if fresh && let Some(doc) = cached.clone() {
            self.memory.write().await.insert(champion_id, doc.clone());
            return Some(doc);
        }

        if self.online.load(Ordering::Relaxed) {
            match self.fetch_champion(champion_id).await {
                Ok(doc) => {
                    self.write_cache(champion_id, &doc);
                    self.memory.write().await.insert(champion_id, doc.clone());
                    info!(
                        champion_id,
                        date = %doc.date,
                        starts = doc.starting_sets.len(),
                        cores = doc.core_sets.len(),
                        "Loaded official ARAM Mayhem build data"
                    );
                    return Some(doc);
                }
                Err(err) => {
                    warn!(
                        champion_id,
                        error = %err,
                        "Failed to fetch official ARAM Mayhem build data"
                    );
                }
            }
        }

        if let Some(doc) = cached {
            self.memory.write().await.insert(champion_id, doc.clone());
            return Some(doc);
        }
        None
    }

    async fn fetch_champion(&self, champion_id: u32) -> Result<MayhemOfficialBuild, String> {
        let url = format!("{OFFICIAL_MAYHEM_URL}{champion_id}");
        let response = self
            .client
            .get(&url)
            .header("Referer", REFERER)
            .send()
            .await
            .map_err(|err| format!("request failed: {err}"))?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status().as_u16()));
        }
        let payload: Value = response
            .json()
            .await
            .map_err(|err| format!("invalid JSON: {err}"))?;
        parse_champion_payload(champion_id, &payload)
            .ok_or_else(|| "unexpected payload shape".to_string())
    }

    fn cache_path(&self, champion_id: u32) -> PathBuf {
        self.cache_root.join(format!("{champion_id}.json"))
    }

    fn read_cache(&self, champion_id: u32) -> Option<MayhemOfficialBuild> {
        let path = self.cache_path(champion_id);
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    fn cache_age(&self, champion_id: u32) -> Option<Duration> {
        let modified = std::fs::metadata(self.cache_path(champion_id))
            .ok()?
            .modified()
            .ok()?;
        SystemTime::now().duration_since(modified).ok()
    }

    fn write_cache(&self, champion_id: u32, doc: &MayhemOfficialBuild) {
        let path = self.cache_path(champion_id);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(raw) = serde_json::to_string(doc) {
            let _ = std::fs::write(path, raw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::{
        BuildAnalytics, ChampionBuild, GameMode, ItemBuildPath, ItemInfo, RunePageSetup,
        SummonerSpellId,
    };

    fn sample_payload() -> Value {
        let inner = serde_json::json!({
            "dtstatdate": "20261228",
            "itemout": "1052,3112$0.0354$0.5206#1058$0.039$0.515",
            "itemshoes": "3020$0.1638$0.4814#3158$0.1647$0.477",
            "itemone_json": "{\"1\":{\"itemone\":\"4633\",\"winrate\":4906,\"showrate\":6935},\"2\":{\"itemone\":\"3089\",\"winrate\":5138,\"showrate\":5354},\"3\":{\"itemone\":\"4629\",\"winrate\":4727,\"showrate\":3103},\"4\":{\"itemone\":\"999999\",\"winrate\":5000,\"showrate\":5000}}",
            "itemcore_json": "{\"2\":{\"itemcore\":\"3084&4633&3089\",\"winrate\":4993,\"showrate\":347},\"1\":{\"itemcore\":\"3084&4633&3065\",\"winrate\":4551,\"showrate\":594}}",
            "itemover_rec": "1_3065,3083,3084,3089,4629,4633_0.0157_0.5264",
            "skill_json": "{\"1\":{\"qwe\":\"1&3&2\",\"sks\":{\"1\":{\"sk\":\"1&2&3&1&1&4&1&3&1&3&4&3&3&2&2\"}}}}"
        });
        let wrapped = serde_json::json!({ "R12345": inner.to_string() });
        serde_json::json!({
            "code": 0,
            "data": { "_fieldValues": wrapped }
        })
    }

    fn sample_catalog() -> StaticCatalog {
        let item = |id: u32, name: &str| ItemInfo {
            id: ItemId(id),
            name: name.into(),
            gold: 3000,
            plaintext: String::new(),
            icon_url: String::new(),
            from: Vec::new(),
        };
        StaticCatalog {
            catalog_version: 3,
            patch: "16.24.1".into(),
            champions: vec![],
            items: vec![
                item(1052, "Amplifying Tome"),
                item(3112, "Guardian's Orb"),
                item(1058, "Needlessly Large Rod"),
                item(3020, "Sorcerer's Shoes"),
                item(3158, "Ionian Boots of Lucidity"),
                item(3084, "Heartsteel"),
                item(4633, "Riftmaker"),
                item(3065, "Spirit Visage"),
                item(3089, "Rabadon's Deathcap"),
                item(4629, "Cosmic Drive"),
            ],
            runes: vec![],
            summoner_spells: vec![],
            augments: vec![],
            recommended_runes: vec![],
            role_play_rates: vec![],
        }
    }

    fn sample_build() -> ChampionBuild {
        ChampionBuild {
            champion_id: diff_types::ChampionId(8),
            mode: GameMode::AramMayhem,
            role: None,
            patch: "16.24.1".into(),
            win_rate: 50.0,
            pick_rate: 5.0,
            runes: RunePageSetup {
                name: "Vladimir · CommunityDragon".into(),
                primary_style_id: 8200,
                sub_style_id: 8300,
                selected_perk_ids: vec![],
            },
            summoner_spells: [SummonerSpellId(4), SummonerSpellId(32)],
            skill_order: vec![SkillKey::Q],
            items: ItemBuildPath {
                starter: vec![ItemId(3112)],
                boots: vec![ItemId(3020)],
                core: vec![ItemId(3089)],
                situational: vec![],
            },
            augments: vec![],
            matchups: vec![],
            analytics: BuildAnalytics {
                total_games: 1_000_000,
                ..Default::default()
            },
        }
    }

    #[test]
    fn parses_rates_order_and_skill_sequence() {
        let parsed = parse_champion_payload(8, &sample_payload()).expect("parsed");
        assert_eq!(parsed.date, "20261228");
        assert_eq!(parsed.starting_sets[0].items, vec![1052, 3112]);
        assert!((parsed.starting_sets[0].win_rate - 52.06).abs() < 0.001);
        assert!((parsed.starting_sets[0].pick_rate - 3.54).abs() < 0.001);
        // Core rows are ordered numerically, not lexicographically.
        assert_eq!(parsed.core_sets[0].items, vec![3084, 4633, 3065]);
        assert_eq!(parsed.core_sets[1].items, vec![3084, 4633, 3089]);
        assert!((parsed.core_sets[0].win_rate - 45.51).abs() < 0.001);
        assert!((parsed.core_sets[0].pick_rate - 5.94).abs() < 0.001);
        assert_eq!(parsed.boots[0].item_id, 3020);
        assert!((parsed.boots[0].win_rate - 48.14).abs() < 0.001);
        assert_eq!(parsed.items[0].item_id, 4633);
        assert!((parsed.items[0].pick_rate - 69.35).abs() < 0.001);
        assert_eq!(parsed.full_builds[0].items.len(), 6);
        assert_eq!(parsed.skill_order.len(), 18);
        assert_eq!(parsed.skill_order[5], SkillKey::R);
        assert_eq!(parsed.skill_order[10], SkillKey::R);
        assert_eq!(parsed.skill_order[15], SkillKey::R);
        assert_eq!(parsed.skill_order[16], SkillKey::W);
        assert_eq!(parsed.skill_order[17], SkillKey::W);
    }

    #[test]
    fn applies_official_items_and_analytics() {
        let parsed = parse_champion_payload(8, &sample_payload()).expect("parsed");
        let catalog = sample_catalog();
        let mut build = sample_build();
        assert!(parsed.apply_to_build(&catalog, &mut build));
        assert_eq!(build.items.starter, vec![ItemId(1052), ItemId(3112)]);
        assert_eq!(
            build.items.core,
            vec![ItemId(3084), ItemId(4633), ItemId(3065)]
        );
        assert_eq!(build.items.boots, vec![ItemId(3020), ItemId(3158)]);
        assert_eq!(build.items.situational, vec![ItemId(3089), ItemId(4629)]);
        assert_eq!(build.skill_order.len(), 18);
        assert_eq!(build.analytics.starting_sets.len(), 2);
        assert_eq!(
            build.analytics.starting_sets[0].items[0].item_id,
            ItemId(1052)
        );
        assert_eq!(build.analytics.starting_sets[0].pick_rate, 3.5);
        assert_eq!(build.analytics.starting_sets[0].games, 35_400);
        assert_eq!(build.analytics.core_sets[0].items[0].item_id, ItemId(3084));
        assert_eq!(build.analytics.core_sets[0].pick_rate, 5.9);
        assert_eq!(build.analytics.core_sets[0].games, 59_400);
        assert_eq!(build.analytics.boots[0].pick_rate, 16.4);
        assert_eq!(build.analytics.boots[0].games, 163_800);
        assert_eq!(build.analytics.starting_sets[0].win_rate, 52.1);
        assert_eq!(build.analytics.core_sets[0].win_rate, 45.5);
    }

    #[test]
    fn rejects_malformed_or_bad_code_payloads() {
        assert!(parse_champion_payload(8, &serde_json::json!({"code": 1})).is_none());
        let payload = serde_json::json!({
            "code": 0,
            "data": { "_fieldValues": {} }
        });
        assert!(parse_champion_payload(8, &payload).is_none());
    }
}
