//! Real ARAM: Mayhem statistics loader backed by `czgreat/aramhex-data` (CC BY-NC 4.0).
//! Provides 64M+ match Champion Win/Pick Rates and Per-Champion × Augment Win Rates,
//! cached locally per patch under `%LOCALAPPDATA%\diff\cache\aramhex\<patch>\`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use diff_types::{
    AugmentId, AugmentInfo, AugmentRarity, AugmentRecommendation, AugmentVerdict, ChampionBuild,
    ChampionId, ItemId, ItemSlotStat, OverlayChampRankEntry, SpellPairStat, StaticCatalog,
    SummonerSpellId, Tier, TierListEntry,
};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::{CoreError, app_data_dir};

const ARAMHEX_RAW_BASE: &str = "https://raw.githubusercontent.com/czgreat/aramhex-data/main";

#[derive(Debug, Clone, Deserialize)]
struct LatestManifest {
    patch: String,
    path: String,
    #[serde(default)]
    matches: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AramHexHeroRow {
    pub games: u32,
    pub wins: u32,
    pub win_rate: f32,
    pub pick_rate: f32,
    #[serde(default)]
    pub rank: u32,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AramHexAugmentRow {
    pub games: u32,
    pub wins: u32,
    pub win_rate: f32,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AramMayhemDataset {
    pub patch: String,
    pub total_matches: u64,
    pub heroes: HashMap<u32, AramHexHeroRow>,
    pub hero_augments: HashMap<u32, HashMap<u32, AramHexAugmentRow>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AramHexItemRow {
    pub item_id: u32,
    pub games: u32,
    #[serde(default)]
    pub wins: u32,
    pub win_rate: f32,
    #[serde(default)]
    pub low_sample: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AramHexCoreBuild {
    pub games: u32,
    #[serde(default)]
    pub wins: u32,
    pub win_rate: f32,
    #[serde(default)]
    pub pick: f32,
    #[serde(default)]
    pub ordered: bool,
    #[serde(default)]
    pub items: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AramHexSpellPair {
    pub spells: [u32; 2],
    pub games: u32,
    #[serde(default)]
    pub wins: u32,
    pub win_rate: f32,
    #[serde(default)]
    pub low_sample: bool,
}

/// Build data loaded from the same `czgreat/aramhex-data` patch directory as the augment
/// dataset: ordered 3-item core builds, popular finished items, boots and summoner spell pairs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AramMayhemBuilds {
    #[serde(default)]
    pub patch: String,
    #[serde(default)]
    pub core_builds: HashMap<u32, Vec<AramHexCoreBuild>>,
    #[serde(default)]
    pub hero_items: HashMap<u32, Vec<AramHexItemRow>>,
    #[serde(default)]
    pub hero_boots: HashMap<u32, Vec<AramHexItemRow>>,
    #[serde(default)]
    pub hero_spells: HashMap<u32, Vec<AramHexSpellPair>>,
}

/// Dataset and pre-computed build reference loaded together for one patch.
#[derive(Debug, Clone, Default)]
pub struct AramHexBundle {
    pub dataset: AramMayhemDataset,
    pub builds: AramMayhemBuilds,
}

#[derive(Debug, Clone, Deserialize)]
struct RawCoreBuild {
    #[serde(default)]
    games: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win: f32,
    #[serde(default)]
    pick: f32,
    #[serde(default)]
    ordered: bool,
    #[serde(default)]
    items: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawItemRow {
    #[serde(default)]
    games: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win_rate: f32,
    #[serde(default)]
    low_sample: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct RawSpellRow {
    #[serde(default)]
    games: u32,
    #[serde(default)]
    wins: u32,
    #[serde(default)]
    win_rate: f32,
    #[serde(default)]
    low_sample: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct RawItemMetadata {
    #[serde(default)]
    types: Vec<String>,
}

impl AramMayhemBuilds {
    pub fn is_loaded(&self) -> bool {
        !self.core_builds.is_empty()
            || !self.hero_items.is_empty()
            || !self.hero_boots.is_empty()
            || !self.hero_spells.is_empty()
    }

    pub fn has_build(&self, champion_id: ChampionId) -> bool {
        self.core_builds
            .get(&champion_id.0)
            .is_some_and(|rows| !rows.is_empty())
            || self
                .hero_items
                .get(&champion_id.0)
                .is_some_and(|rows| !rows.is_empty())
            || self
                .hero_boots
                .get(&champion_id.0)
                .is_some_and(|rows| !rows.is_empty())
            || self
                .hero_spells
                .get(&champion_id.0)
                .is_some_and(|rows| !rows.is_empty())
    }

    /// Applies champion win/pick/sample statistics and summoner spell pairs from the
    /// dataset while leaving items, runes and skill order untouched.
    pub fn apply_profile(
        &self,
        champion_id: ChampionId,
        dataset: &AramMayhemDataset,
        catalog: &StaticCatalog,
        build: &mut ChampionBuild,
    ) {
        let valid_spells: HashSet<u32> = catalog
            .summoner_spells
            .iter()
            .map(|spell| spell.id.0)
            .collect();
        let hero = dataset.heroes.get(&champion_id.0);
        let hero_games = hero
            .map(|row| row.games.max(1))
            .unwrap_or_else(|| build.analytics.total_games.max(1));
        if let Some(hero) = hero {
            build.win_rate = round_one(hero.win_rate * 100.0);
            // aramhex pick_rate is the share of all 10 player slots.
            build.pick_rate = round_one(hero.pick_rate * 1000.0);
            build.analytics.total_games = hero.games;
        }

        let mut spell_rows = self
            .hero_spells
            .get(&champion_id.0)
            .cloned()
            .unwrap_or_default();
        spell_rows.retain(|row| {
            valid_spells.contains(&row.spells[0]) && valid_spells.contains(&row.spells[1])
        });
        spell_rows.sort_by_key(|row| std::cmp::Reverse(row.games));
        if let Some(top) = spell_rows.first() {
            build.summoner_spells = [
                SummonerSpellId(top.spells[0]),
                SummonerSpellId(top.spells[1]),
            ];
        }
        build.analytics.summoner_spells = spell_rows
            .iter()
            .take(6)
            .map(|row| SpellPairStat {
                spells: [
                    SummonerSpellId(row.spells[0]),
                    SummonerSpellId(row.spells[1]),
                ],
                win_rate: round_one(row.win_rate * 100.0),
                pick_rate: percent(row.games, hero_games),
                games: row.games,
            })
            .collect();
    }

    /// Replaces a synthesized or ranked build for ARAM Mayhem with real aramhex item,
    /// spell and champion statistics. Keeps the runes already resolved from CommunityDragon.
    pub fn apply_to_build(
        &self,
        champion_id: ChampionId,
        dataset: &AramMayhemDataset,
        catalog: &StaticCatalog,
        build: &mut ChampionBuild,
    ) -> bool {
        if !self.has_build(champion_id) {
            return false;
        }
        let valid_items: HashSet<u32> = catalog.items.iter().map(|item| item.id.0).collect();
        let hero_games = dataset
            .heroes
            .get(&champion_id.0)
            .map(|row| row.games.max(1))
            .unwrap_or_else(|| build.analytics.total_games.max(1));
        self.apply_profile(champion_id, dataset, catalog, build);

        let core_rows: Vec<AramHexCoreBuild> = self
            .core_builds
            .get(&champion_id.0)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|mut row| {
                row.items.retain(|id| valid_items.contains(id));
                row.items.truncate(3);
                if row.items.is_empty() {
                    None
                } else {
                    Some(row)
                }
            })
            .collect();

        let mut item_rows = self
            .hero_items
            .get(&champion_id.0)
            .cloned()
            .unwrap_or_default();
        item_rows.retain(|row| valid_items.contains(&row.item_id));
        item_rows.sort_by_key(|row| std::cmp::Reverse(row.games));

        let mut boot_rows = self
            .hero_boots
            .get(&champion_id.0)
            .cloned()
            .unwrap_or_default();
        boot_rows.retain(|row| valid_items.contains(&row.item_id));
        boot_rows.sort_by_key(|row| std::cmp::Reverse(row.games));
        let boots: Vec<ItemId> = boot_rows
            .iter()
            .take(2)
            .map(|row| ItemId(row.item_id))
            .collect();
        let boot_ids: HashSet<u32> = boot_rows.iter().map(|row| row.item_id).collect();

        // Core Build = the three most-held completed items in the current patch.
        // The upstream core_builds.json only stores top-5%-band purchase routes with
        // tiny samples, so use it only as a fallback if item holdings are unavailable.
        let mut core_ids: Vec<ItemId> = Vec::new();
        for row in &item_rows {
            if core_ids.len() >= 3 {
                break;
            }
            if boot_ids.contains(&row.item_id) {
                continue;
            }
            let id = ItemId(row.item_id);
            if !core_ids.contains(&id) {
                core_ids.push(id);
            }
        }
        if core_ids.len() < 3 {
            for row in &core_rows {
                for &item_id in &row.items {
                    if core_ids.len() >= 3 {
                        break;
                    }
                    let id = ItemId(item_id);
                    if !boot_ids.contains(&item_id) && !core_ids.contains(&id) {
                        core_ids.push(id);
                    }
                }
            }
        }

        let mut situational: Vec<ItemId> = Vec::new();
        for row in &item_rows {
            if situational.len() >= 5 {
                break;
            }
            let id = ItemId(row.item_id);
            if core_ids.contains(&id) || boots.contains(&id) || situational.contains(&id) {
                continue;
            }
            situational.push(id);
        }

        // aramhex does not publish starting-item combinations, so do not keep a
        // synthesized starter when this fallback path is used.
        build.items.starter.clear();
        if !core_ids.is_empty() {
            build.items.core = core_ids;
        }
        if !boots.is_empty() {
            build.items.boots = boots.clone();
        }
        if !situational.is_empty() {
            build.items.situational = situational;
        }

        // The public aramhex feed contains single-item holdings, not full 3-item
        // combination statistics. Keep core_sets empty so app choices and item-set import
        // use the honest build.items.core path instead of stale top-band route percentages.
        build.analytics.core_sets.clear();
        build.analytics.boots = boot_rows
            .iter()
            .take(4)
            .map(|row| ItemSlotStat {
                item_id: Some(ItemId(row.item_id)),
                win_rate: round_one(row.win_rate * 100.0),
                pick_rate: percent(row.games, hero_games),
                games: row.games,
                avg_time_min: None,
            })
            .collect();

        // aramhex does not publish starting-item or purchase-slot statistics. Drop synthesized
        // values so the UI never presents made-up numbers as ARAM Mayhem data.
        build.analytics.starting_sets.clear();
        build.analytics.early_items.clear();
        build.analytics.item_1.clear();
        build.analytics.item_2.clear();
        build.analytics.item_3.clear();
        build.analytics.item_4.clear();
        build.analytics.item_5.clear();
        true
    }
}

fn round_one(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn percent(games: u32, total_games: u32) -> f32 {
    if total_games == 0 {
        0.0
    } else {
        round_one((games as f32 / total_games as f32) * 100.0).clamp(0.0, 100.0)
    }
}

impl AramMayhemDataset {
    pub fn is_loaded(&self) -> bool {
        !self.heroes.is_empty() && !self.hero_augments.is_empty()
    }

    pub fn champion_tier_list(&self) -> Vec<TierListEntry> {
        let mut entries: Vec<TierListEntry> = self
            .heroes
            .iter()
            .map(|(&cid, row)| {
                let wr = (row.win_rate * 1000.0).round() / 10.0;
                // aramhex pick_rate is share of all 10 slots; multiply by 10 for % of matches
                let pr = (row.pick_rate * 10_000.0).round() / 10.0;
                let tier = if wr >= 54.0 {
                    Tier::SPlus
                } else if wr >= 52.0 {
                    Tier::S
                } else if wr >= 50.2 {
                    Tier::A
                } else if wr >= 48.5 {
                    Tier::B
                } else if wr >= 46.8 {
                    Tier::C
                } else {
                    Tier::D
                };
                let trend = ((wr - 50.0) / 2.0).round().clamp(-3.0, 3.0) as i8;
                TierListEntry {
                    champion_id: ChampionId(cid),
                    role: None,
                    tier,
                    win_rate: wr,
                    pick_rate: pr,
                    ban_rate: 0.0,
                    matches: row.games,
                    counters: Vec::new(),
                    trend,
                }
            })
            .collect();

        entries.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
        entries
    }

    pub fn augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
        catalog_augments: &[AugmentInfo],
    ) -> Vec<AugmentRecommendation> {
        let rarity_map: HashMap<u32, AugmentRarity> = catalog_augments
            .iter()
            .map(|a| (a.id.0, a.rarity))
            .collect();

        if let Some(cid) = champion_id {
            let Some(aug_map) = self.hero_augments.get(&cid.0) else {
                return Vec::new();
            };
            let base_wr = self
                .heroes
                .get(&cid.0)
                .map(|h| h.win_rate * 100.0)
                .unwrap_or(50.0);
            let champ_games = self.heroes.get(&cid.0).map(|h| h.games.max(1)).unwrap_or(1) as f32;

            let mut recs: Vec<AugmentRecommendation> = aug_map
                .iter()
                .filter(|(_, row)| row.games >= 15)
                .map(|(&aug_id, row)| {
                    let wr = (row.win_rate * 1000.0).round() / 10.0;
                    let delta = ((wr - base_wr) * 10.0).round() / 10.0;
                    let tier = tier_from_delta(delta, wr);
                    let pr = ((row.games as f32 / champ_games) * 1000.0).round() / 10.0;
                    let sign = if delta >= 0.0 { "+" } else { "" };
                    let note = format!(
                        "{sign}{delta:.1}pp vs champ avg · {} games",
                        format_games(row.games)
                    );
                    let verdict = if row.low_sample || delta < -1.2 {
                        AugmentVerdict::Reroll
                    } else if delta >= 2.0 {
                        AugmentVerdict::BestPick
                    } else {
                        AugmentVerdict::Pickable
                    };
                    AugmentRecommendation {
                        augment_id: AugmentId(aug_id),
                        rarity: rarity_map
                            .get(&aug_id)
                            .copied()
                            .unwrap_or(AugmentRarity::Gold),
                        tier,
                        win_rate: wr,
                        pick_rate: pr.min(100.0),
                        score: 50.0,
                        delta_pp: delta,
                        rarity_rank: 0,
                        rarity_total: 0,
                        games: row.games,
                        verdict: Some(verdict),
                        synergy_note: Some(note),
                    }
                })
                .collect();

            score_and_rank_augments(&mut recs, base_wr);

            recs.sort_by(|a, b| {
                b.score
                    .total_cmp(&a.score)
                    .then_with(|| b.win_rate.total_cmp(&a.win_rate))
            });
            return recs;
        }

        // Global ARAM Mayhem augment tier list aggregated across all champions
        let mut global: HashMap<u32, (u64, u64)> = HashMap::new();
        for aug_map in self.hero_augments.values() {
            for (&aug_id, row) in aug_map {
                let entry = global.entry(aug_id).or_default();
                entry.0 += row.games as u64;
                entry.1 += row.wins as u64;
            }
        }
        let total_picks: u64 = global.values().map(|(g, _)| *g).sum::<u64>().max(1);

        let mut recs: Vec<AugmentRecommendation> = global
            .into_iter()
            .filter(|(_, (g, _))| *g >= 1_000)
            .map(|(aug_id, (g, w))| {
                let wr = ((w as f64 / g as f64) * 1000.0).round() as f32 / 10.0;
                let pr = ((g as f64 / total_picks as f64) * 1_000.0).round() as f32 / 10.0;
                let delta = ((wr - 50.0) * 10.0).round() / 10.0;
                let verdict = if delta < -1.2 {
                    AugmentVerdict::Reroll
                } else if delta >= 2.0 {
                    AugmentVerdict::BestPick
                } else {
                    AugmentVerdict::Pickable
                };
                AugmentRecommendation {
                    augment_id: AugmentId(aug_id),
                    rarity: rarity_map
                        .get(&aug_id)
                        .copied()
                        .unwrap_or(AugmentRarity::Gold),
                    tier: tier_from_delta(delta, wr),
                    win_rate: wr,
                    pick_rate: pr.min(100.0),
                    score: 50.0,
                    delta_pp: delta,
                    rarity_rank: 0,
                    rarity_total: 0,
                    games: g as u32,
                    verdict: Some(verdict),
                    synergy_note: Some(format!(
                        "Global ARAM Mayhem · {} games",
                        format_games(g as u32)
                    )),
                }
            })
            .collect();

        score_and_rank_augments(&mut recs, 50.0);

        recs.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
        recs
    }

    pub fn rank_entry_for_champion(
        &self,
        champion_id: ChampionId,
        is_local: bool,
        catalog: &StaticCatalog,
    ) -> OverlayChampRankEntry {
        let name = catalog
            .champions
            .iter()
            .find(|c| c.id == champion_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("#{}", champion_id.0));
        let total_champs = self.heroes.len().max(catalog.champions.len()) as u32;
        if let Some(row) = self.heroes.get(&champion_id.0) {
            let wr = (row.win_rate * 1000.0).round() / 10.0;
            let tier = if wr >= 54.0 {
                Tier::SPlus
            } else if wr >= 52.0 {
                Tier::S
            } else if wr >= 50.2 {
                Tier::A
            } else if wr >= 48.5 {
                Tier::B
            } else if wr >= 46.8 {
                Tier::C
            } else {
                Tier::D
            };
            OverlayChampRankEntry {
                champion_id,
                name,
                tier,
                win_rate: wr,
                rank: row.rank,
                total_champs,
                is_local,
                delta_vs_local_pp: 0.0,
                role_tag: None,
                top_augments: Vec::new(),
            }
        } else {
            OverlayChampRankEntry {
                champion_id,
                name,
                tier: Tier::B,
                win_rate: 50.0,
                rank: 0,
                total_champs,
                is_local,
                delta_vs_local_pp: 0.0,
                role_tag: None,
                top_augments: Vec::new(),
            }
        }
    }
}

/// Meta ranking driven by within-rarity pick-share percentiles:
/// 1. Pick share drives the ranking (90% of the percentile blend), because the "best"
///    augment is the consistently picked, proven meta option rather than a niche outlier.
/// 2. Within-rarity Bayesian win-rate delta (10%, prior 300 games anchored at the champion
///    baseline) rewards efficient picks and separates similar-pick options.
/// 3. Low-pick / low-sample augments naturally fall to the bottom of the pick percentile;
///    popular negative-WR traps are gated out of S/S+ tiers entirely.
/// 4. Tiers: top 2 per rarity = S+ (plus exceptionally strong scores), next 4 = S, then
///    A/B/C/D by percentile of eligible entries. Every rarity starts from the same 0..100
///    meta score, so overlay scores compare cleanly across rarities.
fn score_and_rank_augments(recs: &mut [AugmentRecommendation], base_wr: f32) {
    const BAYES_PRIOR_GAMES: f32 = 300.0;
    const PICK_WEIGHT: f32 = 0.90;
    const PERFORMANCE_GATE_PP: f32 = -2.0;
    const MIN_ELIGIBLE_GAMES: u32 = 100;

    for rarity in [
        AugmentRarity::Silver,
        AugmentRarity::Gold,
        AugmentRarity::Prismatic,
    ] {
        let idxs: Vec<usize> = recs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.rarity == rarity)
            .map(|(i, _)| i)
            .collect();
        if idxs.is_empty() {
            continue;
        }

        let bayes_deltas: Vec<f32> = idxs
            .iter()
            .map(|&i| {
                let r = &recs[i];
                let g = r.games as f32;
                let bayes_wr =
                    (r.win_rate * g + base_wr * BAYES_PRIOR_GAMES) / (g + BAYES_PRIOR_GAMES);
                bayes_wr - base_wr
            })
            .collect();
        let pick_rates: Vec<f32> = idxs.iter().map(|&i| recs[i].pick_rate.max(0.0)).collect();
        let pick_pcts = percentile_ranks(&pick_rates);
        let perf_pcts = percentile_ranks(&bayes_deltas);

        let mut ranked: Vec<(usize, bool)> = Vec::with_capacity(idxs.len());
        for (k, &idx) in idxs.iter().enumerate() {
            let bayes_delta = bayes_deltas[k];
            let eligible =
                bayes_delta >= PERFORMANCE_GATE_PP && recs[idx].games >= MIN_ELIGIBLE_GAMES;
            let mut score =
                100.0 * (PICK_WEIGHT * pick_pcts[k] + (1.0 - PICK_WEIGHT) * perf_pcts[k]);
            if !eligible {
                if bayes_delta < PERFORMANCE_GATE_PP {
                    // Popular low-win-rate bait: demote and cap below A tier.
                    score = (score * 0.45).min(44.0);
                } else {
                    // Not enough games to be trusted for the top of the meta list.
                    score = (score * 0.6).min(55.0);
                }
            }
            recs[idx].score = round_one(score.clamp(0.0, 100.0));
            ranked.push((idx, eligible));
        }

        ranked.sort_by(|(a_idx, a_ok), (b_idx, b_ok)| {
            b_ok.cmp(a_ok)
                .then_with(|| recs[*b_idx].score.total_cmp(&recs[*a_idx].score))
                .then_with(|| recs[*b_idx].win_rate.total_cmp(&recs[*a_idx].win_rate))
        });

        let total = ranked.len() as u32;
        let eligible_total = ranked.iter().filter(|(_, ok)| *ok).count().max(1) as f32;
        for (pos, (idx, eligible)) in ranked.into_iter().enumerate() {
            let eligible_rank = pos as u32; // eligible entries are sorted before ineligible ones
            let r = &mut recs[idx];
            r.rarity_rank = (pos + 1) as u32;
            r.rarity_total = total;
            let tier = if eligible {
                let pct = eligible_rank as f32 / eligible_total;
                if eligible_rank < 2 || (pct < 0.05 && r.score >= 90.0) {
                    Tier::SPlus
                } else if eligible_rank < 6 {
                    Tier::S
                } else if pct < 0.36 {
                    Tier::A
                } else if pct < 0.64 {
                    Tier::B
                } else if pct < 0.86 {
                    Tier::C
                } else {
                    Tier::D
                }
            } else if r.score >= 30.0 {
                Tier::C
            } else {
                Tier::D
            };
            r.tier = tier;
            r.verdict = Some(match tier {
                Tier::SPlus | Tier::S => AugmentVerdict::BestPick,
                Tier::D => AugmentVerdict::Reroll,
                _ if r.delta_pp < -2.0 => AugmentVerdict::Reroll,
                _ => AugmentVerdict::Pickable,
            });
        }
    }
}

/// Rank each value from 1.0 (best) down to 0.0 (worst); ties keep deterministic order.
fn percentile_ranks(values: &[f32]) -> Vec<f32> {
    let n = values.len();
    if n <= 1 {
        return vec![1.0; n];
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| values[b].total_cmp(&values[a]));
    let mut out = vec![0.0f32; n];
    let denom = (n - 1) as f32;
    for (pos, idx) in order.into_iter().enumerate() {
        out[idx] = 1.0 - (pos as f32 / denom);
    }
    out
}

fn tier_from_delta(delta: f32, wr: f32) -> Tier {
    if delta >= 3.2 || wr >= 56.5 {
        Tier::SPlus
    } else if delta >= 1.5 || wr >= 53.8 {
        Tier::S
    } else if delta >= 0.0 {
        Tier::A
    } else if delta >= -1.8 {
        Tier::B
    } else if delta >= -3.8 {
        Tier::C
    } else {
        Tier::D
    }
}

fn format_games(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f32 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f32 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub struct AramHexStore {
    cache_root: PathBuf,
    client: reqwest::Client,
}

impl AramHexStore {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .user_agent("diff-companion/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            cache_root: app_data_dir().join("cache").join("aramhex"),
            client,
        }
    }

    pub async fn load(&self, force_refresh: bool) -> Result<AramHexBundle, CoreError> {
        let manifest_url = format!("{ARAMHEX_RAW_BASE}/latest.json");
        let manifest = match self.client.get(&manifest_url).send().await {
            Ok(resp) if resp.status().is_success() => resp.json::<LatestManifest>().await.ok(),
            _ => None,
        };

        let Some(manifest) = manifest else {
            if let Some(cached) = self.load_latest_cached() {
                return Ok(cached);
            }
            return Err(CoreError::Provider(
                "Unable to reach czgreat/aramhex-data".into(),
            ));
        };

        let patch_dir = self.cache_root.join(&manifest.patch);
        let cache_file = patch_dir.join("dataset.json");
        let builds_file = patch_dir.join("builds.json");
        let base = format!("{ARAMHEX_RAW_BASE}/{}", manifest.path.trim_matches('/'));

        let dataset = if !force_refresh
            && let Ok(raw) = std::fs::read_to_string(&cache_file)
            && let Ok(ds) = serde_json::from_str::<AramMayhemDataset>(&raw)
        {
            info!(
                patch = %ds.patch,
                matches = ds.total_matches,
                heroes = ds.heroes.len(),
                "Loaded ARAM Mayhem 64M-match dataset from local cache"
            );
            ds
        } else {
            let ds = self.fetch_dataset(&base, &manifest).await?;
            if let Some(parent) = cache_file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(serialized) = serde_json::to_string(&ds) {
                let _ = std::fs::write(&cache_file, serialized);
            }
            info!(
                patch = %ds.patch,
                matches = ds.total_matches,
                heroes = ds.heroes.len(),
                "Fetched and cached ARAM Mayhem dataset from czgreat/aramhex-data"
            );
            ds
        };

        let builds = if !force_refresh && let Some(cached) = load_builds_file(&builds_file) {
            info!(
                patch = %cached.patch,
                champions = cached.core_builds.len(),
                "Loaded ARAM Mayhem build data from local cache"
            );
            cached
        } else {
            match self.fetch_builds(&base, &manifest.patch).await {
                Ok(builds) => {
                    if let Some(parent) = builds_file.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Ok(serialized) = serde_json::to_string(&builds) {
                        let _ = std::fs::write(&builds_file, serialized);
                    }
                    info!(
                        patch = %builds.patch,
                        champions = builds.core_builds.len(),
                        items = builds.hero_items.len(),
                        "Fetched and cached ARAM Mayhem build data from czgreat/aramhex-data"
                    );
                    builds
                }
                Err(err) => {
                    warn!(error = %err, "Failed to fetch ARAM Mayhem build data; using cached data when available");
                    load_builds_file(&builds_file).unwrap_or_default()
                }
            }
        };

        Ok(AramHexBundle { dataset, builds })
    }

    async fn fetch_dataset(
        &self,
        base: &str,
        manifest: &LatestManifest,
    ) -> Result<AramMayhemDataset, CoreError> {
        let heroes_url = format!("{base}/heroes.json");
        let hero_augs_url = format!("{base}/hero_augments.json");

        let (heroes_res, augs_res) = tokio::try_join!(
            self.client.get(&heroes_url).send(),
            self.client.get(&hero_augs_url).send(),
        )?;

        let heroes_raw: HashMap<String, AramHexHeroRow> =
            heroes_res.error_for_status()?.json().await?;
        let augs_raw: HashMap<String, HashMap<String, AramHexAugmentRow>> =
            augs_res.error_for_status()?.json().await?;

        let heroes: HashMap<u32, AramHexHeroRow> = heroes_raw
            .into_iter()
            .filter_map(|(k, v)| k.parse::<u32>().ok().map(|id| (id, v)))
            .collect();

        let hero_augments: HashMap<u32, HashMap<u32, AramHexAugmentRow>> = augs_raw
            .into_iter()
            .filter_map(|(hk, map)| {
                let hid = hk.parse::<u32>().ok()?;
                let inner: HashMap<u32, AramHexAugmentRow> = map
                    .into_iter()
                    .filter_map(|(ak, av)| ak.parse::<u32>().ok().map(|aid| (aid, av)))
                    .collect();
                Some((hid, inner))
            })
            .collect();

        Ok(AramMayhemDataset {
            patch: manifest.patch.clone(),
            total_matches: manifest.matches,
            heroes,
            hero_augments,
        })
    }

    async fn fetch_builds(&self, base: &str, patch: &str) -> Result<AramMayhemBuilds, CoreError> {
        let core_url = format!("{base}/core_builds.json");
        let items_url = format!("{base}/hero_items.json");
        let holdings_url = format!("{base}/hero_item_holdings.json");
        let spells_url = format!("{base}/hero_spells.json");
        let meta_url = format!("{base}/item_metadata.json");

        let (core_res, items_res, holdings_res, spells_res, meta_res) = tokio::join!(
            self.client.get(&core_url).send(),
            self.client.get(&items_url).send(),
            self.client.get(&holdings_url).send(),
            self.client.get(&spells_url).send(),
            self.client.get(&meta_url).send(),
        );

        let core_raw: HashMap<String, Vec<RawCoreBuild>> =
            parse_json_response(core_res, "core_builds.json").await;
        let items_raw: HashMap<String, HashMap<String, RawItemRow>> =
            parse_json_response(items_res, "hero_items.json").await;
        let holdings_raw: HashMap<String, HashMap<String, RawItemRow>> =
            parse_json_response(holdings_res, "hero_item_holdings.json").await;
        let spells_raw: HashMap<String, HashMap<String, RawSpellRow>> =
            parse_json_response(spells_res, "hero_spells.json").await;
        let meta_raw: HashMap<String, RawItemMetadata> =
            parse_json_response(meta_res, "item_metadata.json").await;

        if core_raw.is_empty() || items_raw.is_empty() {
            return Err(CoreError::Provider(
                "ARAM Mayhem build files are unavailable in czgreat/aramhex-data".into(),
            ));
        }

        Ok(normalize_builds(
            patch,
            core_raw,
            items_raw,
            holdings_raw,
            spells_raw,
            meta_raw,
        ))
    }

    fn load_latest_cached(&self) -> Option<AramHexBundle> {
        let entries = std::fs::read_dir(&self.cache_root).ok()?;
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        dirs.reverse();
        for dir in dirs {
            let file = dir.join("dataset.json");
            if let Ok(raw) = std::fs::read_to_string(&file)
                && let Ok(dataset) = serde_json::from_str::<AramMayhemDataset>(&raw)
            {
                warn!(patch = %dataset.patch, "Loaded offline cached ARAM Mayhem dataset");
                let builds = load_builds_file(&dir.join("builds.json")).unwrap_or_default();
                return Some(AramHexBundle { dataset, builds });
            }
        }
        None
    }
}

async fn parse_json_response<T: serde::de::DeserializeOwned + Default>(
    response: Result<reqwest::Response, reqwest::Error>,
    file_name: &str,
) -> T {
    match response {
        Ok(resp) if resp.status().is_success() => match resp.json::<T>().await {
            Ok(value) => value,
            Err(err) => {
                warn!(file = file_name, error = %err, "Failed to parse aramhex build file");
                T::default()
            }
        },
        Ok(resp) => {
            warn!(
                file = file_name,
                status = resp.status().as_u16(),
                "Failed to fetch aramhex build file"
            );
            T::default()
        }
        Err(err) => {
            warn!(file = file_name, error = %err, "Failed to fetch aramhex build file");
            T::default()
        }
    }
}

fn normalize_builds(
    patch: &str,
    core_raw: HashMap<String, Vec<RawCoreBuild>>,
    items_raw: HashMap<String, HashMap<String, RawItemRow>>,
    holdings_raw: HashMap<String, HashMap<String, RawItemRow>>,
    spells_raw: HashMap<String, HashMap<String, RawSpellRow>>,
    meta_raw: HashMap<String, RawItemMetadata>,
) -> AramMayhemBuilds {
    let boot_ids: HashSet<String> = meta_raw
        .into_iter()
        .filter(|(_, meta)| {
            meta.types
                .iter()
                .any(|kind| kind.eq_ignore_ascii_case("boots"))
        })
        .map(|(id, _)| id)
        .collect();

    let mut core_builds: HashMap<u32, Vec<AramHexCoreBuild>> = HashMap::new();
    for (champ_key, rows) in core_raw {
        let Ok(champion_id) = champ_key.parse::<u32>() else {
            continue;
        };
        let parsed: Vec<AramHexCoreBuild> = rows
            .into_iter()
            .filter_map(|row| {
                let items: Vec<u32> = row
                    .items
                    .iter()
                    .filter_map(|id| id.parse::<u32>().ok())
                    .take(3)
                    .collect();
                if items.is_empty() {
                    return None;
                }
                Some(AramHexCoreBuild {
                    games: row.games,
                    wins: row.wins,
                    win_rate: row.win,
                    pick: row.pick,
                    ordered: row.ordered,
                    items,
                })
            })
            .take(6)
            .collect();
        if !parsed.is_empty() {
            core_builds.insert(champion_id, parsed);
        }
    }

    let mut hero_items: HashMap<u32, Vec<AramHexItemRow>> = HashMap::new();
    for (champ_key, map) in items_raw {
        let Ok(champion_id) = champ_key.parse::<u32>() else {
            continue;
        };
        let mut rows: Vec<AramHexItemRow> = map
            .into_iter()
            .filter_map(|(item_key, row)| {
                let item_id = item_key.parse::<u32>().ok()?;
                if row.games == 0 {
                    return None;
                }
                Some(AramHexItemRow {
                    item_id,
                    games: row.games,
                    wins: row.wins,
                    win_rate: row.win_rate,
                    low_sample: row.low_sample,
                })
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.games));
        rows.truncate(24);
        if !rows.is_empty() {
            hero_items.insert(champion_id, rows);
        }
    }

    let mut hero_boots: HashMap<u32, Vec<AramHexItemRow>> = HashMap::new();
    if !boot_ids.is_empty() {
        for (champ_key, map) in holdings_raw {
            let Ok(champion_id) = champ_key.parse::<u32>() else {
                continue;
            };
            let mut rows: Vec<AramHexItemRow> = map
                .into_iter()
                .filter(|(item_key, _)| boot_ids.contains(item_key))
                .filter_map(|(item_key, row)| {
                    let item_id = item_key.parse::<u32>().ok()?;
                    if row.games == 0 {
                        return None;
                    }
                    Some(AramHexItemRow {
                        item_id,
                        games: row.games,
                        wins: row.wins,
                        win_rate: row.win_rate,
                        low_sample: row.low_sample,
                    })
                })
                .collect();
            rows.sort_by_key(|row| std::cmp::Reverse(row.games));
            rows.truncate(8);
            if !rows.is_empty() {
                hero_boots.insert(champion_id, rows);
            }
        }
    }

    let mut hero_spells: HashMap<u32, Vec<AramHexSpellPair>> = HashMap::new();
    for (champ_key, map) in spells_raw {
        let Ok(champion_id) = champ_key.parse::<u32>() else {
            continue;
        };
        let mut rows: Vec<AramHexSpellPair> = map
            .into_iter()
            .filter_map(|(spell_key, row)| {
                let mut parts = spell_key.split('+');
                let first = parts.next()?.parse::<u32>().ok()?;
                let second = parts.next()?.parse::<u32>().ok()?;
                if parts.next().is_some() {
                    return None;
                }
                let mut spells = [first, second];
                if spells[0] > spells[1] {
                    spells.swap(0, 1);
                }
                Some(AramHexSpellPair {
                    spells,
                    games: row.games,
                    wins: row.wins,
                    win_rate: row.win_rate,
                    low_sample: row.low_sample,
                })
            })
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.games));
        rows.truncate(8);
        if !rows.is_empty() {
            hero_spells.insert(champion_id, rows);
        }
    }

    AramMayhemBuilds {
        patch: patch.to_string(),
        core_builds,
        hero_items,
        hero_boots,
        hero_spells,
    }
}

fn load_builds_file(path: &Path) -> Option<AramMayhemBuilds> {
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<AramMayhemBuilds>(&raw).ok()
}

impl Default for AramHexStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rec(id: u32, wr: f32, pr: f32, games: u32) -> AugmentRecommendation {
        AugmentRecommendation {
            augment_id: AugmentId(id),
            rarity: AugmentRarity::Gold,
            tier: Tier::B,
            win_rate: wr,
            pick_rate: pr,
            score: 0.0,
            delta_pp: wr - 50.0,
            rarity_rank: 0,
            rarity_total: 0,
            games,
            verdict: None,
            synergy_note: None,
        }
    }

    #[test]
    fn blended_calculator_beats_flukes_and_rejects_popular_baits() {
        let mut recs = vec![
            mk_rec(1, 58.0, 14.0, 20_000), // True meta staple
            mk_rec(2, 65.0, 0.2, 20),      // Low-sample fluke
            mk_rec(3, 46.0, 22.0, 30_000), // Popular noob-trap bait
            mk_rec(4, 52.0, 8.0, 10_000),
            mk_rec(5, 50.5, 5.0, 6_000),
            mk_rec(6, 49.0, 4.0, 5_000),
            mk_rec(7, 47.5, 3.0, 4_000),
            mk_rec(8, 54.0, 10.0, 12_000),
        ];

        score_and_rank_augments(&mut recs, 50.0);

        let by_id = |id: u32| recs.iter().find(|r| r.augment_id == AugmentId(id)).unwrap();
        let meta_staple = by_id(1);
        let fluke = by_id(2);
        let bait = by_id(3);

        // High-sample meta staple must outscore the 20-game 65% WR fluke
        assert!(meta_staple.score > fluke.score);
        assert_eq!(meta_staple.tier, Tier::SPlus);
        // Popular 46% WR bait must never be rescued into S/S+/A
        assert!(matches!(bait.tier, Tier::C | Tier::D));
        assert!(bait.score < 45.0);
        assert_eq!(bait.verdict, Some(AugmentVerdict::Reroll));
    }

    #[test]
    fn pick_rate_meta_outranks_niche_high_winrate_augment_and_orders_rarity() {
        let mut recs = vec![
            mk_rec(10, 55.5, 12.0, 500_000), // Meta staple, good WR
            mk_rec(11, 64.0, 0.1, 4_000),    // Niche high-WR (DOOM-like)
            mk_rec(12, 53.0, 8.0, 300_000),
            mk_rec(13, 51.0, 5.0, 180_000),
            mk_rec(14, 50.0, 3.0, 110_000),
            mk_rec(15, 49.0, 2.0, 90_000),
            mk_rec(16, 48.0, 1.0, 50_000),
            mk_rec(17, 47.0, 0.5, 30_000),
        ];
        for rec in &mut recs {
            rec.rarity = AugmentRarity::Gold;
        }

        score_and_rank_augments(&mut recs, 50.0);

        let by_id = |id: u32| recs.iter().find(|r| r.augment_id == AugmentId(id)).unwrap();
        let meta = by_id(10);
        let niche = by_id(11);
        assert_eq!(meta.rarity_rank, 1);
        assert_eq!(meta.tier, Tier::SPlus);
        assert!(meta.score > niche.score);
        assert_ne!(niche.tier, Tier::SPlus);
        assert_ne!(niche.tier, Tier::S);
        // Every entry receives a rank and a tier within the rarity total.
        assert!(
            recs.iter()
                .all(|r| r.rarity_rank >= 1 && r.rarity_total == 8)
        );
        let mut ranked: Vec<_> = recs.iter().map(|r| r.rarity_rank).collect();
        ranked.sort_unstable();
        assert_eq!(ranked, (1..=8).collect::<Vec<_>>());
    }

    #[test]
    fn applies_aramhex_items_spells_and_stats_to_build() {
        use diff_types::{
            BuildAnalytics, ChampionBuild, ItemBuildPath, ItemInfo, ItemSetStat, RunePageSetup,
            SkillKey, SummonerSpellInfo,
        };

        let catalog = StaticCatalog {
            catalog_version: 3,
            patch: "16.24.1".into(),
            champions: vec![],
            items: vec![
                ItemInfo {
                    id: ItemId(123430),
                    name: "Rite of Ruin".into(),
                    gold: 3000,
                    plaintext: String::new(),
                    icon_url: String::new(),
                    from: Vec::new(),
                },
                ItemInfo {
                    id: ItemId(3032),
                    name: "Yun Tal Wildarrows".into(),
                    gold: 3000,
                    plaintext: String::new(),
                    icon_url: String::new(),
                    from: Vec::new(),
                },
                ItemInfo {
                    id: ItemId(6333),
                    name: "Death's Dance".into(),
                    gold: 3300,
                    plaintext: String::new(),
                    icon_url: String::new(),
                    from: Vec::new(),
                },
                ItemInfo {
                    id: ItemId(3031),
                    name: "Infinity Edge".into(),
                    gold: 3500,
                    plaintext: String::new(),
                    icon_url: String::new(),
                    from: Vec::new(),
                },
                ItemInfo {
                    id: ItemId(3006),
                    name: "Berserker's Greaves".into(),
                    gold: 1100,
                    plaintext: String::new(),
                    icon_url: String::new(),
                    from: Vec::new(),
                },
            ],
            runes: vec![],
            summoner_spells: vec![
                SummonerSpellInfo {
                    id: SummonerSpellId(4),
                    key: "SummonerFlash".into(),
                    name: "Flash".into(),
                    icon_url: String::new(),
                },
                SummonerSpellInfo {
                    id: SummonerSpellId(32),
                    key: "SummonerSnowball".into(),
                    name: "Mark".into(),
                    icon_url: String::new(),
                },
            ],
            augments: vec![],
            recommended_runes: vec![],
            role_play_rates: vec![],
        };

        let mut dataset = AramMayhemDataset {
            patch: "16.24".into(),
            total_matches: 64_000_000,
            heroes: HashMap::new(),
            hero_augments: HashMap::new(),
        };
        dataset.heroes.insert(
            157,
            AramHexHeroRow {
                games: 1_000_000,
                wins: 590_000,
                win_rate: 0.59,
                pick_rate: 0.0117,
                rank: 1,
                low_sample: false,
            },
        );

        let mut builds = AramMayhemBuilds {
            patch: "16.24".into(),
            ..Default::default()
        };
        builds.core_builds.insert(
            157,
            vec![AramHexCoreBuild {
                games: 100_000,
                wins: 65_000,
                win_rate: 0.65,
                pick: 0.1,
                ordered: true,
                items: vec![123430, 3032, 6333],
            }],
        );
        builds.hero_items.insert(
            157,
            vec![
                AramHexItemRow {
                    item_id: 3031,
                    games: 400_000,
                    wins: 240_000,
                    win_rate: 0.60,
                    low_sample: false,
                },
                AramHexItemRow {
                    item_id: 3032,
                    games: 300_000,
                    wins: 185_000,
                    win_rate: 0.617,
                    low_sample: false,
                },
                AramHexItemRow {
                    item_id: 6333,
                    games: 200_000,
                    wins: 124_000,
                    win_rate: 0.62,
                    low_sample: false,
                },
                AramHexItemRow {
                    item_id: 123430,
                    games: 100_000,
                    wins: 64_000,
                    win_rate: 0.64,
                    low_sample: false,
                },
                AramHexItemRow {
                    item_id: 999_999, // missing from catalog must be filtered
                    games: 500_000,
                    wins: 300_000,
                    win_rate: 0.60,
                    low_sample: false,
                },
            ],
        );
        builds.hero_boots.insert(
            157,
            vec![AramHexItemRow {
                item_id: 3006,
                games: 420_000,
                wins: 250_000,
                win_rate: 0.595,
                low_sample: false,
            }],
        );
        builds.hero_spells.insert(
            157,
            vec![AramHexSpellPair {
                spells: [4, 32],
                games: 800_000,
                wins: 470_000,
                win_rate: 0.5875,
                low_sample: false,
            }],
        );

        let mut build = ChampionBuild {
            champion_id: ChampionId(157),
            mode: diff_types::GameMode::AramMayhem,
            role: None,
            patch: "16.24.1".into(),
            win_rate: 50.8,
            pick_rate: 6.4,
            runes: RunePageSetup {
                name: "diff • Standard #157".into(),
                primary_style_id: 8000,
                sub_style_id: 8400,
                selected_perk_ids: vec![],
            },
            summoner_spells: [SummonerSpellId(4), SummonerSpellId(32)],
            skill_order: vec![SkillKey::Q],
            items: ItemBuildPath {
                starter: vec![ItemId(3177)],
                boots: vec![ItemId(3158)],
                core: vec![ItemId(3031)],
                situational: vec![],
            },
            matchups: vec![],
            augments: vec![],
            analytics: BuildAnalytics {
                starting_sets: vec![ItemSetStat {
                    items: vec![],
                    win_rate: 50.0,
                    pick_rate: 50.0,
                    games: 1,
                    with_boots: false,
                }],
                ..Default::default()
            },
        };

        assert!(builds.apply_to_build(ChampionId(157), &dataset, &catalog, &mut build));
        assert_eq!(build.win_rate, 59.0);
        assert_eq!(build.pick_rate, 11.7);
        assert_eq!(build.analytics.total_games, 1_000_000);
        assert_eq!(
            build.items.core,
            vec![ItemId(3031), ItemId(3032), ItemId(6333)]
        );
        assert_eq!(build.items.boots, vec![ItemId(3006)]);
        assert_eq!(build.items.situational, vec![ItemId(123430)]);
        assert!(build.items.starter.is_empty());
        assert_eq!(
            build.summoner_spells,
            [SummonerSpellId(4), SummonerSpellId(32)]
        );
        assert!(build.analytics.core_sets.is_empty());
        assert!(build.analytics.starting_sets.is_empty());
        assert!(build.analytics.early_items.is_empty());
    }
}
