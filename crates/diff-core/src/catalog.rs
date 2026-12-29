use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use diff_types::{
    AugmentId, AugmentInfo, AugmentRarity, CacheStatus, ChampionId, ChampionRoleRate,
    ChampionSummary, ItemId, ItemInfo, RecommendedRuneEntry, Role, RuneId, RuneInfo, StaticCatalog,
    SummonerSpellId, SummonerSpellInfo,
};
use serde::Deserialize;
use tracing::{info, warn};

use crate::{CoreError, StaticAssetStore, app_data_dir};

const CATALOG_VERSION: u32 = 4;
const FALLBACK_PATCH: &str = "15.24.1";
const DDRAGON_BASE: &str = "https://ddragon.leagueoflegends.com";
const CDRAGON_BASE: &str =
    "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1";
const CDRAGON_CHERRY_AUGMENTS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/cherry-augments.json";
const CDRAGON_CHERRY_AUGMENTS_PL_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/pl_pl/v1/cherry-augments.json";
const CDRAGON_RUNE_RECS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/champion-rune-recommendations.json";
const CDRAGON_PERKS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perks.json";
const CDRAGON_ITEMS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/items.json";
const CDRAGON_SPELLS_URL: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/summoner-spells.json";
const MERAKI_CHAMPION_RATES_URL: &str =
    "https://cdn.merakianalytics.com/riot/lol/resources/latest/en-US/championrates.json";

pub struct DDragonAssetStore {
    cache_root: PathBuf,
    client: reqwest::Client,
}

impl DDragonAssetStore {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("diff-companion/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            cache_root: app_data_dir().join("cache"),
            client,
        }
    }

    fn patch_cache_file(&self, patch: &str) -> PathBuf {
        self.cache_root.join(patch).join("catalog.json")
    }

    async fn fetch_latest_patch(&self) -> Result<String, CoreError> {
        let versions: Vec<String> = self
            .client
            .get(format!("{DDRAGON_BASE}/api/versions.json"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        versions
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::Provider("empty DDragon versions list".into()))
    }

    async fn fetch_from_network(&self, patch: &str) -> Result<StaticCatalog, CoreError> {
        let champ_url = format!("{DDRAGON_BASE}/cdn/{patch}/data/en_US/champion.json");
        let item_url = format!("{DDRAGON_BASE}/cdn/{patch}/data/en_US/item.json");
        let rune_url = format!("{DDRAGON_BASE}/cdn/{patch}/data/en_US/runesReforged.json");
        let spell_url = format!("{DDRAGON_BASE}/cdn/{patch}/data/en_US/summoner.json");

        let (champs_res, items_res, runes_res, spells_res) = tokio::try_join!(
            self.client.get(&champ_url).send(),
            self.client.get(&item_url).send(),
            self.client.get(&rune_url).send(),
            self.client.get(&spell_url).send(),
        )?;

        let champs_raw: DDragonChampionFile = champs_res.error_for_status()?.json().await?;
        let items_raw: DDragonItemFile = items_res.error_for_status()?.json().await?;
        let runes_raw: Vec<DDragonRuneTree> = runes_res.error_for_status()?.json().await?;
        let spells_raw: DDragonSpellFile = spells_res.error_for_status()?.json().await?;

        let mut champions: Vec<ChampionSummary> = champs_raw
            .data
            .into_values()
            .filter_map(|c| {
                let id = c.key.parse::<u32>().ok()?;
                Some(ChampionSummary {
                    id: ChampionId(id),
                    key: c.id.clone(),
                    name: c.name,
                    title: c.title,
                    tags: c.tags,
                    icon_url: format!("{DDRAGON_BASE}/cdn/{patch}/img/champion/{}.png", c.id),
                })
            })
            .collect();
        champions.sort_by(|a, b| a.name.cmp(&b.name));

        let mut items: Vec<ItemInfo> = items_raw
            .data
            .into_iter()
            .filter_map(|(id_str, item)| {
                let id = id_str.parse::<u32>().ok()?;
                let from = item
                    .from
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|s| s.parse::<u32>().ok().map(ItemId))
                    .collect();
                Some(ItemInfo {
                    id: ItemId(id),
                    name: item.name,
                    gold: item.gold.total,
                    plaintext: item.plaintext.unwrap_or_default(),
                    icon_url: format!("{DDRAGON_BASE}/cdn/{patch}/img/item/{id}.png"),
                    from,
                })
            })
            .collect();
        items.sort_by_key(|i| i.id);

        let mut runes = Vec::new();
        for tree in runes_raw {
            for (slot_idx, slot) in tree.slots.into_iter().enumerate() {
                for r in slot.runes {
                    runes.push(RuneInfo {
                        id: RuneId(r.id),
                        style_id: tree.id,
                        name: r.name,
                        short_desc: strip_html(&r.short_desc),
                        icon_url: format!("{DDRAGON_BASE}/cdn/img/{}", r.icon),
                        is_keystone: slot_idx == 0,
                    });
                }
            }
        }
        // Add stat shards so UI can resolve them cleanly
        runes.extend(stat_shard_runes());

        let mut summoner_spells: Vec<SummonerSpellInfo> = spells_raw
            .data
            .into_values()
            .filter_map(|s| {
                let id = s.key.parse::<u32>().ok()?;
                Some(SummonerSpellInfo {
                    id: SummonerSpellId(id),
                    key: s.id.clone(),
                    name: s.name,
                    icon_url: format!("{DDRAGON_BASE}/cdn/{patch}/img/spell/{}.png", s.id),
                })
            })
            .collect();
        summoner_spells.sort_by_key(|s| s.id);

        // Fetch CommunityDragon live game data + Meraki live role playrates in parallel
        let (
            cdragon_augs_res,
            cdragon_runes_res,
            cdragon_perks_res,
            cdragon_items_res,
            cdragon_spells_res,
            meraki_rates_res,
        ) = tokio::join!(
            self.fetch_cdragon_augments(),
            self.fetch_cdragon_rune_recommendations(),
            self.fetch_cdragon_perks(),
            self.fetch_cdragon_items(),
            self.fetch_cdragon_spells(),
            self.fetch_meraki_role_playrates(),
        );

        // Merge CommunityDragon perks.json (fixes missing stat shards 5010/5013 & fresher descriptions)
        if let Ok(cd_perks) = cdragon_perks_res {
            let mut by_id: HashMap<RuneId, usize> =
                runes.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
            for p in cd_perks {
                let id = RuneId(p.id);
                let desc = strip_html(&p.short_desc);
                let icon = cdragon_asset_url(&p.icon_path);
                if let Some(&idx) = by_id.get(&id) {
                    if !desc.is_empty() {
                        runes[idx].short_desc = desc;
                    }
                    if runes[idx].icon_url.is_empty() && !icon.is_empty() {
                        runes[idx].icon_url = icon;
                    }
                } else if p.id >= 5000 && p.id < 5100 {
                    by_id.insert(id, runes.len());
                    runes.push(RuneInfo {
                        id,
                        style_id: 5000,
                        name: p.name,
                        short_desc: desc,
                        icon_url: icon,
                        is_keystone: false,
                    });
                }
            }
        }

        // Merge CommunityDragon items.json (newest patch items + live prices + clean descriptions)
        if let Ok(cd_items) = cdragon_items_res {
            let mut by_id: HashMap<ItemId, usize> =
                items.iter().enumerate().map(|(i, it)| (it.id, i)).collect();
            for it in cd_items {
                if it.id == 0 || it.name.trim().is_empty() {
                    continue;
                }
                let id = ItemId(it.id);
                let desc = strip_html(&it.description);
                let short_desc: String = desc.chars().take(160).collect();
                let icon = cdragon_asset_url(&it.icon_path);
                let from: Vec<ItemId> = it.from.into_iter().map(ItemId).collect();
                if let Some(&idx) = by_id.get(&id) {
                    if it.price_total > 0 {
                        items[idx].gold = it.price_total;
                    }
                    if items[idx].plaintext.trim().is_empty() && !short_desc.is_empty() {
                        items[idx].plaintext = short_desc;
                    }
                    if items[idx].from.is_empty() && !from.is_empty() {
                        items[idx].from = from;
                    }
                } else if it.in_store || it.display_in_item_sets {
                    by_id.insert(id, items.len());
                    items.push(ItemInfo {
                        id,
                        name: it.name,
                        gold: it.price_total,
                        plaintext: short_desc,
                        icon_url: icon,
                        from,
                    });
                }
            }
            items.sort_by_key(|i| i.id);
        }

        // Merge CommunityDragon summoner-spells.json (ensures Snowball, Arena Flee, etc. exist)
        if let Ok(cd_spells) = cdragon_spells_res {
            let mut by_id: HashMap<SummonerSpellId, usize> = summoner_spells
                .iter()
                .enumerate()
                .map(|(i, s)| (s.id, i))
                .collect();
            for sp in cd_spells {
                if sp.id == 0 || sp.name.trim().is_empty() {
                    continue;
                }
                let id = SummonerSpellId(sp.id);
                if let std::collections::hash_map::Entry::Vacant(e) = by_id.entry(id) {
                    let icon = cdragon_asset_url(&sp.icon_path);
                    e.insert(summoner_spells.len());
                    summoner_spells.push(SummonerSpellInfo {
                        id,
                        key: sp.name.replace(' ', ""),
                        name: sp.name,
                        icon_url: icon,
                    });
                }
            }
            summoner_spells.sort_by_key(|s| s.id);
        }

        let mut augments = fallback_augments();
        if let Ok(cdragon_augments) = cdragon_augs_res {
            let mut seen: HashMap<AugmentId, usize> = augments
                .iter()
                .enumerate()
                .map(|(idx, a)| (a.id, idx))
                .collect();
            for aug in cdragon_augments {
                if let Some(&idx) = seen.get(&aug.id) {
                    augments[idx].icon_url = aug.icon_url;
                } else {
                    seen.insert(aug.id, augments.len());
                    augments.push(aug);
                }
            }
        }

        let recommended_runes = cdragon_runes_res.unwrap_or_default();
        let role_play_rates = meraki_rates_res.unwrap_or_default();

        Ok(StaticCatalog {
            catalog_version: CATALOG_VERSION,
            patch: patch.to_string(),
            champions,
            items,
            runes,
            summoner_spells,
            augments,
            recommended_runes,
            role_play_rates,
        })
    }

    async fn fetch_cdragon_augments(&self) -> Result<Vec<AugmentInfo>, CoreError> {
        let (en_res, pl_res) = tokio::join!(
            self.client.get(CDRAGON_CHERRY_AUGMENTS_URL).send(),
            self.client.get(CDRAGON_CHERRY_AUGMENTS_PL_URL).send(),
        );
        let parsed: Vec<CDragonCherryAugment> = en_res?.error_for_status()?.json().await?;

        let mut pl_names: HashMap<u32, String> = HashMap::new();
        if let Ok(resp) = pl_res
            && let Ok(ok_resp) = resp.error_for_status()
            && let Ok(pl_list) = ok_resp.json::<Vec<CDragonCherryAugment>>().await
        {
            for item in pl_list {
                let trimmed = item.name_tra.trim();
                if !trimmed.is_empty() {
                    pl_names.insert(item.id, trimmed.to_string());
                }
            }
        }

        let augments = parsed
            .into_iter()
            .filter(|a| !a.name_tra.trim().is_empty())
            .map(|a| {
                let rarity = match a.rarity.as_str() {
                    "kSilver" => AugmentRarity::Silver,
                    "kGold" => AugmentRarity::Gold,
                    _ => AugmentRarity::Prismatic,
                };
                let icon_path = a
                    .augment_small_icon_path
                    .unwrap_or_default()
                    .trim_start_matches("/lol-game-data/assets/")
                    .trim_start_matches('/')
                    .to_lowercase();
                let icon_url = if icon_path.is_empty() {
                    String::new()
                } else {
                    format!("https://raw.communitydragon.org/latest/game/{icon_path}")
                };
                let mut aliases = Vec::new();
                if let Some(pl) = pl_names.get(&a.id)
                    && !pl.eq_ignore_ascii_case(&a.name_tra)
                {
                    aliases.push(pl.clone());
                }
                AugmentInfo {
                    id: AugmentId(a.id),
                    name: a.name_tra,
                    aliases,
                    description: String::new(),
                    rarity,
                    icon_url,
                    tags: vec!["aram-mayhem".into()],
                }
            })
            .collect();
        Ok(augments)
    }

    async fn fetch_cdragon_rune_recommendations(
        &self,
    ) -> Result<Vec<RecommendedRuneEntry>, CoreError> {
        let resp = self
            .client
            .get(CDRAGON_RUNE_RECS_URL)
            .send()
            .await?
            .error_for_status()?;
        let raw: Vec<CDragonChampRuneGroup> = resp.json().await?;

        // CommunityDragon keeps multiple historical date snapshots per championId
        // (e.g. 2026-03-14 AND 2026-11-30). Keep ONLY the newest group per championId!
        let mut latest_by_champ: HashMap<u32, (String, Vec<CDragonRuneRec>)> = HashMap::new();
        for group in raw {
            let newest_id = group
                .rune_recommendations
                .iter()
                .map(|r| r.recommendation_id.as_str())
                .max()
                .unwrap_or("")
                .to_string();

            let should_replace = match latest_by_champ.get(&group.champion_id) {
                None => true,
                Some((prev_id, _)) => newest_id >= *prev_id,
            };
            if should_replace {
                latest_by_champ.insert(group.champion_id, (newest_id, group.rune_recommendations));
            }
        }

        let mut out = Vec::new();
        for (champ_id, (_, recs)) in latest_by_champ {
            for rec in recs {
                if rec.perk_ids.len() < 6 {
                    continue;
                }
                out.push(RecommendedRuneEntry {
                    champion_id: ChampionId(champ_id),
                    map_id: rec.map_id,
                    position: rec.position,
                    is_default: rec.is_default_position,
                    primary_style_id: rec.primary_perk_style_id,
                    sub_style_id: rec.secondary_perk_style_id,
                    perk_ids: rec.perk_ids.into_iter().map(RuneId).collect(),
                    summoner_spell_ids: rec
                        .summoner_spell_ids
                        .into_iter()
                        .map(SummonerSpellId)
                        .collect(),
                });
            }
        }
        Ok(out)
    }

    async fn fetch_cdragon_perks(&self) -> Result<Vec<CDragonPerk>, CoreError> {
        let resp = self
            .client
            .get(CDRAGON_PERKS_URL)
            .send()
            .await?
            .error_for_status()?;
        Ok(resp.json().await?)
    }

    async fn fetch_cdragon_items(&self) -> Result<Vec<CDragonItem>, CoreError> {
        let resp = self
            .client
            .get(CDRAGON_ITEMS_URL)
            .send()
            .await?
            .error_for_status()?;
        Ok(resp.json().await?)
    }

    async fn fetch_cdragon_spells(&self) -> Result<Vec<CDragonSpell>, CoreError> {
        let resp = self
            .client
            .get(CDRAGON_SPELLS_URL)
            .send()
            .await?
            .error_for_status()?;
        Ok(resp.json().await?)
    }

    async fn fetch_meraki_role_playrates(&self) -> Result<Vec<ChampionRoleRate>, CoreError> {
        let resp = self
            .client
            .get(MERAKI_CHAMPION_RATES_URL)
            .send()
            .await?
            .error_for_status()?;
        let parsed: MerakiRatesResponse = resp.json().await?;
        let mut out = Vec::new();
        for (champ_id_str, roles_map) in parsed.data {
            let Ok(cid) = champ_id_str.parse::<u32>() else {
                continue;
            };
            for (role_str, stats) in roles_map {
                if stats.play_rate <= 0.05 {
                    continue;
                }
                let role = match role_str.as_str() {
                    "TOP" => Role::Top,
                    "JUNGLE" => Role::Jungle,
                    "MIDDLE" => Role::Mid,
                    "BOTTOM" => Role::Adc,
                    "UTILITY" => Role::Support,
                    _ => continue,
                };
                out.push(ChampionRoleRate {
                    champion_id: ChampionId(cid),
                    role,
                    play_rate: stats.play_rate,
                });
            }
        }
        Ok(out)
    }

    fn build_status(&self, catalog: &StaticCatalog, loaded_from_network: bool) -> CacheStatus {
        CacheStatus {
            patch: catalog.patch.clone(),
            cache_dir: self.cache_root.join(&catalog.patch).display().to_string(),
            champions_count: catalog.champions.len() as u32,
            items_count: catalog.items.len() as u32,
            runes_count: catalog.runes.len() as u32,
            augments_count: catalog.augments.len() as u32,
            loaded_from_network,
        }
    }
}

impl Default for DDragonAssetStore {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl StaticAssetStore for DDragonAssetStore {
    async fn load_catalog(
        &self,
        force_refresh: bool,
    ) -> Result<(StaticCatalog, CacheStatus), CoreError> {
        let target_patch = match self.fetch_latest_patch().await {
            Ok(p) => p,
            Err(err) => {
                warn!(error = %err, "Unable to reach DDragon versions API, checking local cache");
                if let Some(cached) = self.load_any_cached_catalog() {
                    let status = self.build_status(&cached, false);
                    return Ok((cached, status));
                }
                let fallback = fallback_catalog();
                let status = self.build_status(&fallback, false);
                return Ok((fallback, status));
            }
        };

        let cache_file = self.patch_cache_file(&target_patch);
        if !force_refresh
            && cache_file.exists()
            && let Ok(raw) = std::fs::read_to_string(&cache_file)
            && let Ok(catalog) = serde_json::from_str::<StaticCatalog>(&raw)
        {
            let has_broken_icon = catalog
                .augments
                .iter()
                .any(|a| a.icon_url.contains("/assets/assets/"));
            if catalog.catalog_version >= CATALOG_VERSION
                && !has_broken_icon
                && !catalog.recommended_runes.is_empty()
                && catalog.augments.len() >= 400
            {
                info!(patch = %catalog.patch, "Loaded static catalog from local patch cache");
                let status = self.build_status(&catalog, false);
                return Ok((catalog, status));
            }
        }

        match self.fetch_from_network(&target_patch).await {
            Ok(catalog) => {
                if let Some(parent) = cache_file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Ok(serialized) = serde_json::to_string(&catalog) {
                    let _ = std::fs::write(&cache_file, serialized);
                }
                info!(
                    patch = %catalog.patch,
                    champions = catalog.champions.len(),
                    augments = catalog.augments.len(),
                    "Fetched and cached static catalog"
                );
                let status = self.build_status(&catalog, true);
                Ok((catalog, status))
            }
            Err(err) => {
                warn!(error = %err, "Failed to fetch DDragon catalog, using fallback");
                let fallback = fallback_catalog();
                let status = self.build_status(&fallback, false);
                Ok((fallback, status))
            }
        }
    }
}

impl DDragonAssetStore {
    fn load_any_cached_catalog(&self) -> Option<StaticCatalog> {
        let entries = std::fs::read_dir(&self.cache_root).ok()?;
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        dirs.reverse();

        for dir in dirs {
            let file = dir.join("catalog.json");
            if let Ok(raw) = std::fs::read_to_string(&file)
                && let Ok(catalog) = serde_json::from_str::<StaticCatalog>(&raw)
            {
                return Some(catalog);
            }
        }
        None
    }
}

fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut inside_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Deserialize)]
struct DDragonChampionFile {
    data: HashMap<String, DDragonChampion>,
}

#[derive(Deserialize)]
struct DDragonChampion {
    id: String,
    key: String,
    name: String,
    title: String,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct DDragonItemFile {
    data: HashMap<String, DDragonItem>,
}

#[derive(Deserialize)]
struct DDragonItem {
    name: String,
    plaintext: Option<String>,
    gold: DDragonGold,
    #[serde(default)]
    from: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct DDragonGold {
    total: u32,
}

#[derive(Deserialize)]
struct DDragonRuneTree {
    id: u32,
    slots: Vec<DDragonRuneSlot>,
}

#[derive(Deserialize)]
struct DDragonRuneSlot {
    runes: Vec<DDragonRune>,
}

#[derive(Deserialize)]
struct DDragonRune {
    id: u32,
    name: String,
    icon: String,
    #[serde(rename = "shortDesc")]
    short_desc: String,
}

#[derive(Deserialize)]
struct DDragonSpellFile {
    data: HashMap<String, DDragonSpell>,
}

#[derive(Deserialize)]
struct DDragonSpell {
    id: String,
    key: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonCherryAugment {
    id: u32,
    #[serde(rename = "nameTRA", default)]
    name_tra: String,
    #[serde(default)]
    rarity: String,
    augment_small_icon_path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonChampRuneGroup {
    champion_id: u32,
    #[serde(default)]
    rune_recommendations: Vec<CDragonRuneRec>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonRuneRec {
    #[serde(default)]
    position: String,
    #[serde(default)]
    map_id: u32,
    #[serde(default)]
    is_default_position: bool,
    #[serde(default)]
    primary_perk_style_id: u32,
    #[serde(default)]
    secondary_perk_style_id: u32,
    #[serde(default)]
    perk_ids: Vec<u32>,
    #[serde(default)]
    summoner_spell_ids: Vec<u32>,
    #[serde(default)]
    recommendation_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonPerk {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    short_desc: String,
    #[serde(default)]
    icon_path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonItem {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    price_total: u32,
    #[serde(default)]
    in_store: bool,
    #[serde(default)]
    display_in_item_sets: bool,
    #[serde(default)]
    icon_path: String,
    #[serde(default)]
    from: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CDragonSpell {
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon_path: String,
}

#[derive(Deserialize)]
struct MerakiRatesResponse {
    #[serde(default)]
    data: HashMap<String, HashMap<String, MerakiRoleStat>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MerakiRoleStat {
    #[serde(default)]
    play_rate: f32,
}

fn cdragon_asset_url(raw_path: &str) -> String {
    let trimmed = raw_path
        .trim_start_matches("/lol-game-data/assets/")
        .trim_start_matches('/')
        .to_lowercase();
    if trimmed.is_empty() {
        String::new()
    } else if trimmed.starts_with("v1/") {
        format!("{CDRAGON_BASE}/{}", trimmed.trim_start_matches("v1/"))
    } else {
        format!("https://raw.communitydragon.org/latest/game/{trimmed}")
    }
}

fn stat_shard_runes() -> Vec<RuneInfo> {
    vec![
        RuneInfo {
            id: RuneId(5008),
            style_id: 5000,
            name: "Adaptive Force".into(),
            short_desc: "+9 Adaptive Force".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsAdaptiveForceIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5005),
            style_id: 5000,
            name: "Attack Speed".into(),
            short_desc: "+10% Attack Speed".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsAttackSpeedIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5007),
            style_id: 5000,
            name: "Ability Haste".into(),
            short_desc: "+8 Ability Haste".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsCDRScalingIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5001),
            style_id: 5000,
            name: "Health Scaling".into(),
            short_desc: "+10-180 Health".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsHealthPlusIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5011),
            style_id: 5000,
            name: "Health".into(),
            short_desc: "+65 Health".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsHealthScalingIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5010),
            style_id: 5000,
            name: "Move Speed".into(),
            short_desc: "+2% Move Speed".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsMovementSpeedIcon.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(5013),
            style_id: 5000,
            name: "Tenacity & Slow Resist".into(),
            short_desc: "+10% Tenacity and Slow Resist".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/StatMods/StatModsTenacityIcon.png"
            ),
            is_keystone: false,
        },
    ]
}

pub fn fallback_augments() -> Vec<AugmentInfo> {
    vec![
        // Prismatic
        AugmentInfo {
            id: AugmentId(9001),
            name: "Jeweled Gauntlet".into(),
            description: "Your abilities can critically strike for 140% damage. Gain 25% Critical Strike Chance.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["ap".into(), "burst".into(), "crit".into()],
        },
        AugmentInfo {
            id: AugmentId(9002),
            name: "Mystic Punch".into(),
            description: "Your attacks reduce your remaining ability cooldowns by 1.25 seconds.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["on-hit".into(), "bruiser".into(), "haste".into()],
        },
        AugmentInfo {
            id: AugmentId(9003),
            name: "Tap Dancer".into(),
            description: "Your attacks grant 10 Move Speed, stacking infinitely. Gain Attack Speed equal to 10% of your Move Speed.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["adc".into(), "attack-speed".into(), "mobility".into()],
        },
        AugmentInfo {
            id: AugmentId(9004),
            name: "Goliath".into(),
            description: "Become large, gaining 35% Health and 15% Adaptive Force.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["tank".into(), "bruiser".into(), "scaling".into()],
        },
        AugmentInfo {
            id: AugmentId(9005),
            name: "Eureka".into(),
            description: "Gain Ability Haste equal to 30% of your Ability Power.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["ap".into(), "haste".into(), "mage".into()],
        },
        AugmentInfo {
            id: AugmentId(9006),
            name: "Blade Waltz".into(),
            description: "Replace a summoner spell with Blade Waltz: become untargetable and dash to enemies 8 times dealing physical damage.".into(),
            rarity: AugmentRarity::Prismatic,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["assassin".into(), "bruiser".into(), "on-hit".into()],
        },
        // Gold
        AugmentInfo {
            id: AugmentId(8001),
            name: "Recursion".into(),
            description: "Gain 60 Ability Haste.".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["haste".into(), "mage".into(), "support".into()],
        },
        AugmentInfo {
            id: AugmentId(8002),
            name: "Scoped Weapons".into(),
            description: "Gain 75 Attack Range (50 for ranged champions).".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["adc".into(), "range".into()],
        },
        AugmentInfo {
            id: AugmentId(8003),
            name: "Rabble Rousing".into(),
            description: "Using an ability restores 5–60 (+1% max Health) Health.".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["sustain".into(), "bruiser".into(), "spam".into()],
        },
        AugmentInfo {
            id: AugmentId(8004),
            name: "Phenomenal Evil".into(),
            description: "Permanently gain 1 Ability Power when you hit enemies with abilities.".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["ap".into(), "scaling".into(), "poke".into()],
        },
        AugmentInfo {
            id: AugmentId(8005),
            name: "Perseverance".into(),
            description: "Gain 800% base Health Regeneration, increased to 1600% while below 25% Health.".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["tank".into(), "sustain".into()],
        },
        AugmentInfo {
            id: AugmentId(8006),
            name: "Executioner".into(),
            description: "Deal 15% more damage to enemies below 50% Health. Reset basic abilities on takedown.".into(),
            rarity: AugmentRarity::Gold,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["assassin".into(), "burst".into(), "reset".into()],
        },
        // Silver
        AugmentInfo {
            id: AugmentId(7001),
            name: "Deft".into(),
            description: "Gain 60% Attack Speed.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["adc".into(), "attack-speed".into()],
        },
        AugmentInfo {
            id: AugmentId(7002),
            name: "Witchful Thinking".into(),
            description: "Gain 70 Ability Power.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["ap".into(), "mage".into()],
        },
        AugmentInfo {
            id: AugmentId(7003),
            name: "Blunt Force".into(),
            description: "Increase your Attack Damage by 15%.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["ad".into(), "bruiser".into(), "assassin".into()],
        },
        AugmentInfo {
            id: AugmentId(7004),
            name: "Mind to Matter".into(),
            description: "Increase max Health by half of your Mana.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["mana".into(), "tank".into(), "mage".into()],
        },
        AugmentInfo {
            id: AugmentId(7005),
            name: "Ocean Soul".into(),
            description: "Gain the Ocean Dragon Soul, healing and restoring Mana on champion damage.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["sustain".into(), "teamfight".into()],
        },
        AugmentInfo {
            id: AugmentId(7006),
            name: "Shadow Runner".into(),
            description: "After dashing, blinking, or exiting stealth, gain 300 Move Speed for 2 seconds.".into(),
            rarity: AugmentRarity::Silver,
            icon_url: String::new(),
            aliases: Vec::new(),
            tags: vec!["mobility".into(), "assassin".into()],
        },
    ]
}

pub fn fallback_catalog() -> StaticCatalog {
    let p = FALLBACK_PATCH;
    let champ = |id: u32, key: &str, name: &str, title: &str, tags: &[&str]| ChampionSummary {
        id: ChampionId(id),
        key: key.into(),
        name: name.into(),
        title: title.into(),
        tags: tags.iter().map(|t| (*t).into()).collect(),
        icon_url: format!("{DDRAGON_BASE}/cdn/{p}/img/champion/{key}.png"),
    };

    let champions = vec![
        champ(266, "Aatrox", "Aatrox", "the Darkin Blade", &["Fighter"]),
        champ(
            103,
            "Ahri",
            "Ahri",
            "the Nine-Tailed Fox",
            &["Mage", "Assassin"],
        ),
        champ(
            51,
            "Caitlyn",
            "Caitlyn",
            "the Sheriff of Piltover",
            &["Marksman"],
        ),
        champ(
            122,
            "Darius",
            "Darius",
            "the Hand of Noxus",
            &["Fighter", "Tank"],
        ),
        champ(
            81,
            "Ezreal",
            "Ezreal",
            "the Prodigal Explorer",
            &["Marksman", "Mage"],
        ),
        champ(222, "Jinx", "Jinx", "the Loose Cannon", &["Marksman"]),
        champ(
            145,
            "Kaisa",
            "Kai'Sa",
            "Daughter of the Void",
            &["Marksman", "Mage"],
        ),
        champ(
            55,
            "Katarina",
            "Katarina",
            "the Sinister Blade",
            &["Assassin", "Mage"],
        ),
        champ(
            64,
            "LeeSin",
            "Lee Sin",
            "the Blind Monk",
            &["Fighter", "Assassin"],
        ),
        champ(
            99,
            "Lux",
            "Lux",
            "the Lady of Luminosity",
            &["Mage", "Support"],
        ),
        champ(
            111,
            "Nautilus",
            "Nautilus",
            "the Titan of the Depths",
            &["Tank", "Support"],
        ),
        champ(
            61,
            "Orianna",
            "Orianna",
            "the Lady of Clockwork",
            &["Mage", "Support"],
        ),
        champ(
            517,
            "Sylas",
            "Sylas",
            "the Unshackled",
            &["Mage", "Assassin"],
        ),
        champ(
            412,
            "Thresh",
            "Thresh",
            "the Chain Warden",
            &["Support", "Tank"],
        ),
        champ(
            254,
            "Vi",
            "Vi",
            "the Piltover Enforcer",
            &["Fighter", "Assassin"],
        ),
        champ(
            234,
            "Viego",
            "Viego",
            "The Ruined King",
            &["Fighter", "Assassin"],
        ),
        champ(
            157,
            "Yasuo",
            "Yasuo",
            "the Unforgiven",
            &["Fighter", "Assassin"],
        ),
        champ(238, "Zed", "Zed", "the Master of Shadows", &["Assassin"]),
    ];

    let item = |id: u32, name: &str, gold: u32, plaintext: &str| ItemInfo {
        id: ItemId(id),
        name: name.into(),
        gold,
        plaintext: plaintext.into(),
        icon_url: format!("{DDRAGON_BASE}/cdn/{p}/img/item/{id}.png"),
        from: Vec::new(),
    };

    let items = vec![
        item(
            1055,
            "Doran's Blade",
            450,
            "Good starting item for attackers",
        ),
        item(1056, "Doran's Ring", 400, "Good starting item for casters"),
        item(1054, "Doran's Shield", 450, "Good defensive starting item"),
        item(1101, "Scorchclaw Pup", 450, "Jungle companion"),
        item(3865, "World Atlas", 400, "Support quest item"),
        item(
            3006,
            "Berserker's Greaves",
            1100,
            "Attack Speed & Move Speed",
        ),
        item(
            3020,
            "Sorcerer's Shoes",
            1100,
            "Magic Penetration & Move Speed",
        ),
        item(
            3047,
            "Plated Steelcaps",
            1200,
            "Armor & Auto-Attack Reduction",
        ),
        item(3111, "Mercury's Treads", 1200, "Magic Resist & Tenacity"),
        item(
            3158,
            "Ionian Boots of Lucidity",
            900,
            "Ability Haste & Summoner Haste",
        ),
        item(
            3009,
            "Boots of Swiftness",
            1000,
            "High Move Speed & Slow Resist",
        ),
        item(6655, "Luden's Companion", 2850, "Burst AP & Mana"),
        item(3118, "Malignance", 2700, "Ultimate Haste & Magic Shred"),
        item(4645, "Shadowflame", 3200, "Magic Pen & Critical Burn"),
        item(3089, "Rabadon's Deathcap", 3600, "Massive Ability Power"),
        item(3157, "Zhonya's Hourglass", 3250, "AP, Armor & Stasis"),
        item(3135, "Void Staff", 3000, "40% Magic Penetration"),
        item(3031, "Infinity Edge", 3600, "Critical Strike Damage"),
        item(
            6672,
            "Kraken Slayer",
            3100,
            "Every 3rd attack deals bonus damage",
        ),
        item(3085, "Runaan's Hurricane", 2650, "Bolts hit nearby targets"),
        item(
            3036,
            "Lord Dominik's Regards",
            3100,
            "Armor Penetration & Crit",
        ),
        item(
            3072,
            "Bloodthirster",
            3400,
            "AD, Lifesteal & Overheal Shield",
        ),
        item(6692, "Eclipse", 2900, "AD, Haste & Dueling Shield"),
        item(6610, "Sundered Sky", 3100, "First attack crits & heals"),
        item(3071, "Black Cleaver", 3000, "Armor Shred & Health"),
        item(3053, "Sterak's Gage", 3200, "Lifeline Shield & Tenacity"),
        item(6333, "Death's Dance", 3300, "Staggers damage taken"),
        item(
            3190,
            "Locket of the Iron Solari",
            2200,
            "Team Shield Active",
        ),
        item(3050, "Zeke's Convergence", 2200, "Frostfire Tempest on R"),
        item(3109, "Knight's Vow", 2200, "Redirect ally damage"),
        item(
            3142,
            "Youmuu's Ghostblade",
            2800,
            "Lethality & Out-of-Combat Speed",
        ),
        item(6697, "Hubris", 3000, "Stacking AD on takedowns"),
        item(6694, "Serylda's Grudge", 3000, "Armor Penetration & Slow"),
    ];

    let mut runes = vec![
        RuneInfo {
            id: RuneId(8112),
            style_id: 8100,
            name: "Electrocute".into(),
            short_desc: "3 hits deal adaptive burst".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Domination/Electrocute/Electrocute.png"
            ),
            is_keystone: true,
        },
        RuneInfo {
            id: RuneId(8010),
            style_id: 8000,
            name: "Conqueror".into(),
            short_desc: "Stacking Adaptive Force & healing".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/Conqueror/Conqueror.png"
            ),
            is_keystone: true,
        },
        RuneInfo {
            id: RuneId(8008),
            style_id: 8000,
            name: "Lethal Tempo".into(),
            short_desc: "Stacking Attack Speed & on-hit".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/LethalTempo/LethalTempoTemp.png"
            ),
            is_keystone: true,
        },
        RuneInfo {
            id: RuneId(8229),
            style_id: 8200,
            name: "Arcane Comet".into(),
            short_desc: "Abilities hurl a damaging comet".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Sorcery/ArcaneComet/ArcaneComet.png"
            ),
            is_keystone: true,
        },
        RuneInfo {
            id: RuneId(8439),
            style_id: 8400,
            name: "Aftershock".into(),
            short_desc: "Immobilizing grants resists & blast".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Resolve/VeteranAftershock/VeteranAftershock.png"
            ),
            is_keystone: true,
        },
        RuneInfo {
            id: RuneId(8126),
            style_id: 8100,
            name: "Cheap Shot".into(),
            short_desc: "Bonus true damage vs impaired".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Domination/CheapShot/CheapShot.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8138),
            style_id: 8100,
            name: "Eyeball Collection".into(),
            short_desc: "Adaptive Force on takedowns".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Domination/EyeballCollection/EyeballCollection.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8106),
            style_id: 8100,
            name: "Ultimate Hunter".into(),
            short_desc: "Ultimate Haste per bounty stack".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Domination/UltimateHunter/UltimateHunter.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(9111),
            style_id: 8000,
            name: "Triumph".into(),
            short_desc: "Takedowns restore health & gold".into(),
            icon_url: format!("{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/Triumph.png"),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(9104),
            style_id: 8000,
            name: "Legend: Alacrity".into(),
            short_desc: "Permanent Attack Speed stacks".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/LegendAlacrity/LegendAlacrity.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(9105),
            style_id: 8000,
            name: "Legend: Haste".into(),
            short_desc: "Permanent Basic Ability Haste".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/LegendHaste/LegendHaste.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8014),
            style_id: 8000,
            name: "Coup de Grace".into(),
            short_desc: "More damage to low HP enemies".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Precision/CoupDeGrace/CoupDeGrace.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8299),
            style_id: 8200,
            name: "Last Stand".into(),
            short_desc: "More damage when low HP".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Sorcery/LastStand/LastStand.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8226),
            style_id: 8200,
            name: "Manaflow Band".into(),
            short_desc: "Max Mana & Mana regen".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Sorcery/ManaflowBand/ManaflowBand.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8210),
            style_id: 8200,
            name: "Transcendence".into(),
            short_desc: "Ability Haste & takedown refund".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Sorcery/Transcendence/Transcendence.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8237),
            style_id: 8200,
            name: "Scorch".into(),
            short_desc: "Abilities burn champions".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Sorcery/Scorch/Scorch.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8446),
            style_id: 8400,
            name: "Demolish".into(),
            short_desc: "Charge powerful turret attack".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Resolve/Demolish/Demolish.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8473),
            style_id: 8400,
            name: "Bone Plating".into(),
            short_desc: "Block damage from 3 attacks".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Resolve/BonePlating/BonePlating.png"
            ),
            is_keystone: false,
        },
        RuneInfo {
            id: RuneId(8451),
            style_id: 8400,
            name: "Overgrowth".into(),
            short_desc: "Gain max HP near dying minions".into(),
            icon_url: format!(
                "{DDRAGON_BASE}/cdn/img/perk-images/Styles/Resolve/Overgrowth/Overgrowth.png"
            ),
            is_keystone: false,
        },
    ];
    runes.extend(stat_shard_runes());

    let spell = |id: u32, key: &str, name: &str| SummonerSpellInfo {
        id: SummonerSpellId(id),
        key: key.into(),
        name: name.into(),
        icon_url: format!("{DDRAGON_BASE}/cdn/{p}/img/spell/{key}.png"),
    };
    let summoner_spells = vec![
        spell(4, "SummonerFlash", "Flash"),
        spell(14, "SummonerDot", "Ignite"),
        spell(12, "SummonerTeleport", "Teleport"),
        spell(7, "SummonerHeal", "Heal"),
        spell(11, "SummonerSmite", "Smite"),
        spell(21, "SummonerBarrier", "Barrier"),
        spell(32, "SummonerSnowball", "Mark"),
    ];

    StaticCatalog {
        catalog_version: 0,
        patch: p.into(),
        champions,
        items,
        runes,
        summoner_spells,
        augments: fallback_augments(),
        recommended_runes: Vec::new(),
        role_play_rates: Vec::new(),
    }
}
