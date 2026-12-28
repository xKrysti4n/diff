//! Real ARAM: Mayhem statistics loader backed by `czgreat/aramhex-data` (CC BY-NC 4.0).
//! Provides 64M+ match Champion Win/Pick Rates and Per-Champion × Augment Win Rates,
//! cached locally per patch under `%LOCALAPPDATA%\diff\cache\aramhex\<patch>\`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use diff_types::{
    AugmentId, AugmentInfo, AugmentRarity, AugmentRecommendation, AugmentVerdict, ChampionId,
    OverlayChampRankEntry, StaticCatalog, Tier, TierListEntry,
};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::{app_data_dir, CoreError};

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
            let champ_games = self
                .heroes
                .get(&cid.0)
                .map(|h| h.games.max(1))
                .unwrap_or(1) as f32;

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
                let pr = ((g as f64 / total_picks as f64) * 100_000.0).round() as f32 / 10.0;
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
                    synergy_note: Some(format!("Global ARAM Mayhem · {} games", format_games(g as u32))),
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

/// MetaSRC-inspired blended augment calculator:
/// 1. Bayesian-smoothed win-rate delta (`m = 120` pseudo-games anchored at champion `base_wr`)
///    so 25-game flukes cannot steal top spots from 20k-game meta staples.
/// 2. Within-rarity Z-score blend: 72% performance (`z_wr`) + 28% log-scaled popularity (`z_pr`).
/// 3. Bait-guard: popularity ONLY amplifies augments performing above baseline (`bayes_delta >= 0`),
///    so heavily over-picked low-WR traps stay in low tiers.
/// 4. Maps to a 0..100 Meta Score (centered at 50.0) and assigns 6 RPG rarity tiers by
///    within-rarity percentile (Top 8% = Mythic S+, 22% = S, 45% = A, 70% = B, 88% = C, rest D).
fn score_and_rank_augments(recs: &mut [AugmentRecommendation], base_wr: f32) {
    const BAYES_PRIOR_GAMES: f32 = 120.0;

    for rarity in [
        AugmentRarity::Silver,
        AugmentRarity::Gold,
        AugmentRarity::Prismatic,
    ] {
        let mut idxs: Vec<usize> = recs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.rarity == rarity)
            .map(|(i, _)| i)
            .collect();
        if idxs.is_empty() {
            continue;
        }

        let n_items = idxs.len() as f32;
        let bayes_deltas: Vec<f32> = idxs
            .iter()
            .map(|&i| {
                let r = &recs[i];
                let g = r.games as f32;
                let bayes_wr = (r.win_rate * g + base_wr * BAYES_PRIOR_GAMES) / (g + BAYES_PRIOR_GAMES);
                bayes_wr - base_wr
            })
            .collect();
        let log_prs: Vec<f32> = idxs
            .iter()
            .map(|&i| (1.0 + recs[i].pick_rate.max(0.0)).ln())
            .collect();

        let mean_wr = bayes_deltas.iter().sum::<f32>() / n_items;
        let std_wr = (bayes_deltas
            .iter()
            .map(|v| (v - mean_wr).powi(2))
            .sum::<f32>()
            / n_items)
            .sqrt()
            .max(1.2);

        let mean_pr = log_prs.iter().sum::<f32>() / n_items;
        let std_pr = (log_prs
            .iter()
            .map(|v| (v - mean_pr).powi(2))
            .sum::<f32>()
            / n_items)
            .sqrt()
            .max(0.35);

        for (k, &idx) in idxs.iter().enumerate() {
            let bd = bayes_deltas[k];
            let z_wr = ((bd - mean_wr) / std_wr).clamp(-2.8, 3.2);
            let z_pr_raw = ((log_prs[k] - mean_pr) / std_pr).clamp(-1.6, 1.6);
            // Bait-guard: popularity only boosts positive-delta augments; negative-WR traps get no lift
            let z_pr = if bd >= 0.0 {
                z_pr_raw
            } else {
                z_pr_raw.min(0.0) * 0.5
            };
            let blend_z = 0.72 * z_wr + 0.28 * z_pr;
            let score = ((50.0 + blend_z * 18.0).clamp(10.0, 99.0) * 10.0).round() / 10.0;
            recs[idx].score = score;
        }

        idxs.sort_by(|&a, &b| {
            recs[b]
                .score
                .total_cmp(&recs[a].score)
                .then_with(|| recs[b].win_rate.total_cmp(&recs[a].win_rate))
        });

        let total = idxs.len() as u32;
        for (pos, idx) in idxs.into_iter().enumerate() {
            recs[idx].rarity_rank = (pos + 1) as u32;
            recs[idx].rarity_total = total;

            let pct = pos as f32 / total.max(1) as f32;
            let sc = recs[idx].score;
            let tier = if total >= 6 {
                if pct < 0.08 || (sc >= 82.0 && recs[idx].delta_pp >= 2.0) {
                    Tier::SPlus
                } else if pct < 0.22 {
                    Tier::S
                } else if pct < 0.45 {
                    Tier::A
                } else if pct < 0.70 {
                    Tier::B
                } else if pct < 0.88 {
                    Tier::C
                } else {
                    Tier::D
                }
            } else {
                tier_from_delta(recs[idx].delta_pp, recs[idx].win_rate)
            };
            recs[idx].tier = tier;
            recs[idx].verdict = Some(match tier {
                Tier::SPlus | Tier::S => AugmentVerdict::BestPick,
                Tier::D => AugmentVerdict::Reroll,
                _ if recs[idx].delta_pp < -1.5 => AugmentVerdict::Reroll,
                _ => AugmentVerdict::Pickable,
            });
        }
    }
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

    pub async fn load(&self, force_refresh: bool) -> Result<AramMayhemDataset, CoreError> {
        let manifest_url = format!("{ARAMHEX_RAW_BASE}/latest.json");
        let manifest = match self.client.get(&manifest_url).send().await {
            Ok(resp) if resp.status().is_success() => resp.json::<LatestManifest>().await.ok(),
            _ => None,
        };

        let Some(manifest) = manifest else {
            if let Some(cached) = self.load_latest_cached() {
                return Ok(cached);
            }
            return Err(CoreError::Provider("Unable to reach czgreat/aramhex-data".into()));
        };

        let cache_file = self.cache_root.join(&manifest.patch).join("dataset.json");
        if !force_refresh && cache_file.exists() {
            if let Ok(raw) = std::fs::read_to_string(&cache_file) {
                if let Ok(ds) = serde_json::from_str::<AramMayhemDataset>(&raw) {
                    info!(
                        patch = %ds.patch,
                        matches = ds.total_matches,
                        heroes = ds.heroes.len(),
                        "Loaded ARAM Mayhem 64M-match dataset from local cache"
                    );
                    return Ok(ds);
                }
            }
        }

        let base = format!("{ARAMHEX_RAW_BASE}/{}", manifest.path.trim_matches('/'));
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

        let dataset = AramMayhemDataset {
            patch: manifest.patch.clone(),
            total_matches: manifest.matches,
            heroes,
            hero_augments,
        };

        if let Some(parent) = cache_file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(serialized) = serde_json::to_string(&dataset) {
            let _ = std::fs::write(&cache_file, serialized);
        }

        info!(
            patch = %dataset.patch,
            matches = dataset.total_matches,
            heroes = dataset.heroes.len(),
            "Fetched and cached ARAM Mayhem dataset from czgreat/aramhex-data"
        );
        Ok(dataset)
    }

    fn load_latest_cached(&self) -> Option<AramMayhemDataset> {
        let entries = std::fs::read_dir(&self.cache_root).ok()?;
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        dirs.reverse();
        for dir in dirs {
            let file = dir.join("dataset.json");
            if let Ok(raw) = std::fs::read_to_string(&file) {
                if let Ok(ds) = serde_json::from_str::<AramMayhemDataset>(&raw) {
                    warn!(patch = %ds.patch, "Loaded offline cached ARAM Mayhem dataset");
                    return Some(ds);
                }
            }
        }
        None
    }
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
    }
}
