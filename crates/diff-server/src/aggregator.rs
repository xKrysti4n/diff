//! Statistical Meta Aggregator implementing Lolalytics / DraftGap best practices:
//! - Bayesian Smoothing (Beta-Binomial prior `m = 30, p = 0.50`) for low-sample stability
//! - Role-normalized Z-score tiering (`S+` through `D`)
//! - `Delta 2` matchup advantage (`actual_smoothed_wr - expected_wr(A, B)`)
//! - Most-winning / Bayesian-scored Runes, Summoner Spells, Boots, Core/Situational Items & Augments

use std::collections::HashMap;

use anyhow::Result;
use diff_types::{
    AugmentId, AugmentRarity, AugmentRecommendation, ChampionBuild, ChampionId, GameMode,
    ItemBuildPath, ItemId, MatchupEntry, Role, RuneId, RunePageSetup, SkillKey, SummonerSpellId,
    Tier, TierListEntry,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::riot_models::{map_queue_id, map_team_position, short_patch, MatchDto};

const BAYESIAN_PRIOR_GAMES: f32 = 30.0;
const BAYESIAN_PRIOR_WR: f32 = 0.50;
const BOOT_IDS: &[u32] = &[3006, 3009, 3020, 3047, 3111, 3158, 3005, 3170, 3171, 3172, 3173, 3174, 3175];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaSnapshot {
    pub patch: String,
    pub total_matches: u32,
    pub tier_lists: HashMap<GameMode, Vec<TierListEntry>>,
    pub builds: HashMap<String, ChampionBuild>,
    pub global_augments: Vec<AugmentRecommendation>,
}

pub fn build_key(mode: GameMode, champion_id: ChampionId, role: Option<Role>) -> String {
    let r = role.map(|r| format!("{r:?}")).unwrap_or_else(|| "Any".into());
    format!("{mode:?}:{}:{r}", champion_id.0)
}

/// Beta-Binomial Bayesian smoothed win rate in `[0.0, 100.0]`.
pub fn bayesian_win_rate(wins: u32, games: u32, prior_weight: f32) -> f32 {
    let wr = (wins as f32 + prior_weight * BAYESIAN_PRIOR_WR) / (games as f32 + prior_weight);
    (wr * 1000.0).round() / 10.0
}

/// Expected win rate for Champion A vs Champion B using logistic independence (`Delta 2` baseline).
pub fn expected_matchup_wr(wr_a_pct: f32, wr_b_pct: f32) -> f32 {
    let a = (wr_a_pct / 100.0).clamp(0.05, 0.95);
    let b = (wr_b_pct / 100.0).clamp(0.05, 0.95);
    let num = a * (1.0 - b);
    let den = num + b * (1.0 - a);
    (num / den) * 100.0
}

pub fn z_score_to_tier(z: f32) -> Tier {
    if z >= 1.4 {
        Tier::SPlus
    } else if z >= 0.7 {
        Tier::S
    } else if z >= 0.0 {
        Tier::A
    } else if z >= -0.7 {
        Tier::B
    } else if z >= -1.3 {
        Tier::C
    } else {
        Tier::D
    }
}

#[derive(Default)]
struct ChampAcc {
    games: u32,
    wins: u32,
    rune_pages: HashMap<(u32, u32, Vec<u32>), (u32, u32)>,
    spells: HashMap<(u32, u32), (u32, u32)>,
    items: HashMap<u32, (u32, u32)>,
    matchups: HashMap<u32, (u32, u32)>,
    augments: HashMap<u32, (u32, u32)>,
}

pub fn aggregate_from_db(conn: &Connection) -> Result<MetaSnapshot> {
    let mut stmt = conn.prepare("SELECT payload_json FROM match_samples")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;

    let mut matches = Vec::new();
    for row in rows {
        if let Ok(json) = row {
            if let Ok(m) = serde_json::from_str::<MatchDto>(&json) {
                matches.push(m);
            }
        }
    }

    Ok(aggregate_matches(&matches))
}

pub fn aggregate_matches(matches: &[MatchDto]) -> MetaSnapshot {
    if matches.is_empty() {
        return MetaSnapshot::default();
    }

    let patch = matches
        .last()
        .map(|m| short_patch(&m.info.game_version))
        .unwrap_or_else(|| "15.24.1".into());

    let mut mode_games: HashMap<GameMode, u32> = HashMap::new();
    let mut mode_bans: HashMap<(GameMode, u32), u32> = HashMap::new();
    let mut accs: HashMap<(GameMode, u32, Option<Role>), ChampAcc> = HashMap::new();
    let mut global_augs: HashMap<u32, (u32, u32)> = HashMap::new();

    for m in matches {
        if m.info.game_duration < 300 {
            continue;
        }
        let mode = map_queue_id(m.info.queue_id);
        *mode_games.entry(mode).or_default() += 1;

        for team in &m.info.teams {
            for ban in &team.bans {
                if ban.champion_id > 0 {
                    *mode_bans.entry((mode, ban.champion_id as u32)).or_default() += 1;
                }
            }
        }

        for p in &m.info.participants {
            let role = if matches!(mode, GameMode::RankedSolo | GameMode::Normal) {
                map_team_position(&p.team_position)
            } else {
                None
            };

            let acc = accs.entry((mode, p.champion_id, role)).or_default();
            acc.games += 1;
            if p.win {
                acc.wins += 1;
            }

            if p.summoner1_id > 0 && p.summoner2_id > 0 {
                let mut pair = [p.summoner1_id, p.summoner2_id];
                pair.sort_unstable();
                let entry = acc.spells.entry((pair[0], pair[1])).or_default();
                entry.0 += 1;
                if p.win {
                    entry.1 += 1;
                }
            }

            if let Some(ref perks) = p.perks {
                if perks.styles.len() >= 2 {
                    let primary = perks.styles[0].style;
                    let sub = perks.styles[1].style;
                    let mut ids: Vec<u32> = perks.styles[0]
                        .selections
                        .iter()
                        .chain(perks.styles[1].selections.iter())
                        .map(|s| s.perk)
                        .collect();
                    ids.extend_from_slice(&[
                        perks.stat_perks.offense,
                        perks.stat_perks.flex,
                        perks.stat_perks.defense,
                    ]);
                    let entry = acc.rune_pages.entry((primary, sub, ids)).or_default();
                    entry.0 += 1;
                    if p.win {
                        entry.1 += 1;
                    }
                }
            }

            for item_id in p.items() {
                if item_id > 0 {
                    let entry = acc.items.entry(item_id).or_default();
                    entry.0 += 1;
                    if p.win {
                        entry.1 += 1;
                    }
                }
            }

            for aug_id in p.augments() {
                if aug_id > 0 {
                    let e1 = acc.augments.entry(aug_id).or_default();
                    e1.0 += 1;
                    if p.win {
                        e1.1 += 1;
                    }
                    let e2 = global_augs.entry(aug_id).or_default();
                    e2.0 += 1;
                    if p.win {
                        e2.1 += 1;
                    }
                }
            }

            // Same-role lane opponent matchup tracking
            if let Some(r) = role {
                if let Some(opp) = m.info.participants.iter().find(|other| {
                    other.team_id != p.team_id && map_team_position(&other.team_position) == Some(r)
                }) {
                    let entry = acc.matchups.entry(opp.champion_id).or_default();
                    entry.0 += 1;
                    if p.win {
                        entry.1 += 1;
                    }
                }
            }
        }
    }

    // Precompute smoothed base win rates for Delta 2 matchup calculation
    let base_wrs: HashMap<(GameMode, u32, Option<Role>), f32> = accs
        .iter()
        .map(|(&k, acc)| (k, bayesian_win_rate(acc.wins, acc.games, BAYESIAN_PRIOR_GAMES)))
        .collect();

    // Group composite scores by (mode, role) for Z-score tiering
    let mut group_scores: HashMap<(GameMode, Option<Role>), Vec<f32>> = HashMap::new();
    let mut raw_scores: HashMap<(GameMode, u32, Option<Role>), (f32, f32, f32, f32)> =
        HashMap::new();

    for (&(mode, cid, role), acc) in &accs {
        let total_m = (*mode_games.get(&mode).unwrap_or(&1)).max(1) as f32;
        let wr = base_wrs[&(mode, cid, role)];
        let pr = ((acc.games as f32 / total_m) * 100.0).min(100.0);
        let bans = *mode_bans.get(&(mode, cid)).unwrap_or(&0) as f32;
        let br = ((bans / total_m) * 100.0).min(100.0);

        let composite = wr * 0.75 + (pr + 1.0).ln() * 2.5 + br * 0.08;
        group_scores.entry((mode, role)).or_default().push(composite);
        raw_scores.insert((mode, cid, role), (wr, pr, br, composite));
    }

    let group_stats: HashMap<(GameMode, Option<Role>), (f32, f32)> = group_scores
        .iter()
        .map(|(&k, vals)| {
            let n = vals.len().max(1) as f32;
            let mean = vals.iter().sum::<f32>() / n;
            let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n;
            (k, (mean, var.sqrt().max(0.5)))
        })
        .collect();

    let mut tier_lists: HashMap<GameMode, Vec<TierListEntry>> = HashMap::new();
    let mut builds: HashMap<String, ChampionBuild> = HashMap::new();

    for (&(mode, cid, role), acc) in &accs {
        let (wr, pr, br, composite) = raw_scores[&(mode, cid, role)];
        let (mean, std_dev) = group_stats[&(mode, role)];
        let tier = z_score_to_tier((composite - mean) / std_dev);

        tier_lists.entry(mode).or_default().push(TierListEntry {
            champion_id: ChampionId(cid),
            role,
            tier,
            win_rate: wr,
            pick_rate: (pr * 10.0).round() / 10.0,
            ban_rate: (br * 10.0).round() / 10.0,
            matches: acc.games,
        });

        // Best rune page
        let runes = acc
            .rune_pages
            .iter()
            .max_by(|a, b| {
                let sa = bayesian_win_rate(a.1 .1, a.1 .0, 10.0) + (a.1 .0 as f32).ln() * 1.5;
                let sb = bayesian_win_rate(b.1 .1, b.1 .0, 10.0) + (b.1 .0 as f32).ln() * 1.5;
                sa.total_cmp(&sb)
            })
            .map(|((primary, sub, ids), _)| RunePageSetup {
                name: format!("diff • Riot Meta #{cid}"),
                primary_style_id: *primary,
                sub_style_id: *sub,
                selected_perk_ids: ids.iter().copied().map(RuneId).collect(),
            })
            .unwrap_or_else(|| RunePageSetup {
                name: format!("diff • Riot Meta #{cid}"),
                primary_style_id: 8000,
                sub_style_id: 8200,
                selected_perk_ids: vec![],
            });

        // Best summoner spell pair
        let summoner_spells = acc
            .spells
            .iter()
            .max_by_key(|(_, (g, _))| *g)
            .map(|((s1, s2), _)| [SummonerSpellId(*s1), SummonerSpellId(*s2)])
            .unwrap_or([SummonerSpellId(4), SummonerSpellId(14)]);

        // Boots, Core & Situational items
        let mut sorted_items: Vec<(u32, u32, f32)> = acc
            .items
            .iter()
            .map(|(&id, &(g, w))| (id, g, bayesian_win_rate(w, g, 12.0)))
            .collect();
        sorted_items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.total_cmp(&a.2)));

        let boots: Vec<ItemId> = sorted_items
            .iter()
            .filter(|(id, _, _)| BOOT_IDS.contains(id))
            .take(2)
            .map(|(id, _, _)| ItemId(*id))
            .collect();
        let non_boots: Vec<ItemId> = sorted_items
            .iter()
            .filter(|(id, _, _)| !BOOT_IDS.contains(id))
            .map(|(id, _, _)| ItemId(*id))
            .collect();

        let core = non_boots.iter().take(3).copied().collect();
        let situational = non_boots.iter().skip(3).take(3).copied().collect();

        // Matchup Delta 2
        let mut matchups: Vec<MatchupEntry> = acc
            .matchups
            .iter()
            .map(|(&opp_id, &(g, w))| {
                let actual = bayesian_win_rate(w, g, 15.0);
                let opp_wr = *base_wrs.get(&(mode, opp_id, role)).unwrap_or(&50.0);
                let expected = expected_matchup_wr(wr, opp_wr);
                let delta = ((actual - expected) * 10.0).round() / 10.0;
                MatchupEntry {
                    opponent_id: ChampionId(opp_id),
                    win_rate: actual,
                    delta,
                    matches: g,
                }
            })
            .collect();
        matchups.sort_by(|a, b| b.matches.cmp(&a.matches));
        matchups.truncate(6);

        let augments: Vec<AugmentRecommendation> = acc
            .augments
            .iter()
            .map(|(&aug_id, &(g, w))| {
                let awr = bayesian_win_rate(w, g, 15.0);
                AugmentRecommendation {
                    augment_id: AugmentId(aug_id),
                    rarity: AugmentRarity::Gold,
                    tier: if awr >= 55.0 {
                        Tier::SPlus
                    } else if awr >= 52.0 {
                        Tier::S
                    } else {
                        Tier::A
                    },
                    win_rate: awr,
                    pick_rate: ((g as f32 / acc.games.max(1) as f32) * 1000.0).round() / 10.0,
                    delta_pp: ((awr - 50.0) * 10.0).round() / 10.0,
                    rarity_rank: 0,
                    rarity_total: 0,
                    games: g,
                    verdict: None,
                    synergy_note: Some("Aggregated from Riot Match-V5 data".into()),
                }
            })
            .collect();

        builds.insert(
            build_key(mode, ChampionId(cid), role),
            ChampionBuild {
                champion_id: ChampionId(cid),
                mode,
                role,
                patch: patch.clone(),
                win_rate: wr,
                pick_rate: (pr * 10.0).round() / 10.0,
                runes,
                summoner_spells,
                skill_order: default_skill_order(),
                items: ItemBuildPath {
                    starter: vec![],
                    boots,
                    core,
                    situational,
                },
                matchups,
                augments,
            },
        );
    }

    for list in tier_lists.values_mut() {
        list.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
    }

    let total_aug_picks: u32 = global_augs.values().map(|(g, _)| *g).sum::<u32>().max(1);
    let mut global_augments: Vec<AugmentRecommendation> = global_augs
        .into_iter()
        .map(|(aug_id, (g, w))| {
            let awr = bayesian_win_rate(w, g, 20.0);
            AugmentRecommendation {
                augment_id: AugmentId(aug_id),
                rarity: AugmentRarity::Gold,
                tier: if awr >= 55.0 {
                    Tier::SPlus
                } else if awr >= 52.0 {
                    Tier::S
                } else {
                    Tier::A
                },
                win_rate: awr,
                pick_rate: ((g as f32 / total_aug_picks as f32) * 1000.0).round() / 10.0,
                delta_pp: ((awr - 50.0) * 10.0).round() / 10.0,
                rarity_rank: 0,
                rarity_total: 0,
                games: g,
                verdict: None,
                synergy_note: Some("Riot Match-V5 aggregated".into()),
            }
        })
        .collect();
    global_augments.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate));

    MetaSnapshot {
        patch,
        total_matches: matches.len() as u32,
        tier_lists,
        builds,
        global_augments,
    }
}

fn default_skill_order() -> Vec<SkillKey> {
    use SkillKey::*;
    vec![Q, W, E, Q, Q, R, Q, W, Q, W, R, W, W, E, E, R, E, E]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::riot_models::*;

    #[test]
    fn bayesian_smoothing_prevents_small_sample_overfitting() {
        // 4 wins in 5 games = 80% raw, but smoothed with prior m=30 -> ~54.3%
        let smoothed = bayesian_win_rate(4, 5, 30.0);
        assert!(smoothed > 52.0 && smoothed < 56.0, "got {smoothed}");
    }

    #[test]
    fn delta2_expected_winrate_is_symmetric() {
        let exp = expected_matchup_wr(55.0, 45.0);
        assert!(exp > 58.0 && exp < 62.0, "got {exp}");
        assert!((expected_matchup_wr(50.0, 50.0) - 50.0).abs() < 0.01);
    }

    #[test]
    fn aggregates_match_v5_into_tierlist_and_builds() {
        let sample = MatchDto {
            metadata: MatchMetadata {
                match_id: "EUW1_1001".into(),
                participants: vec![],
            },
            info: MatchInfo {
                game_duration: 1820,
                game_version: "15.24.642.1234".into(),
                queue_id: 420,
                participants: vec![
                    ParticipantDto {
                        champion_id: 103,
                        team_id: 100,
                        team_position: "MIDDLE".into(),
                        win: true,
                        summoner1_id: 4,
                        summoner2_id: 14,
                        item0: 3118,
                        item1: 3020,
                        item2: 4645,
                        item3: 3089,
                        item4: 0,
                        item5: 0,
                        player_augment1: 0,
                        player_augment2: 0,
                        player_augment3: 0,
                        player_augment4: 0,
                        player_augment5: 0,
                        player_augment6: 0,
                        perks: Some(PerksDto {
                            stat_perks: PerkStatsDto {
                                offense: 5008,
                                flex: 5008,
                                defense: 5001,
                            },
                            styles: vec![
                                PerkStyleDto {
                                    style: 8100,
                                    selections: vec![
                                        PerkSelectionDto { perk: 8112 },
                                        PerkSelectionDto { perk: 8126 },
                                        PerkSelectionDto { perk: 8138 },
                                        PerkSelectionDto { perk: 8106 },
                                    ],
                                },
                                PerkStyleDto {
                                    style: 8200,
                                    selections: vec![
                                        PerkSelectionDto { perk: 8226 },
                                        PerkSelectionDto { perk: 8210 },
                                    ],
                                },
                            ],
                        }),
                    },
                    ParticipantDto {
                        champion_id: 517,
                        team_id: 200,
                        team_position: "MIDDLE".into(),
                        win: false,
                        summoner1_id: 4,
                        summoner2_id: 14,
                        item0: 3152,
                        item1: 3020,
                        item2: 0,
                        item3: 0,
                        item4: 0,
                        item5: 0,
                        player_augment1: 0,
                        player_augment2: 0,
                        player_augment3: 0,
                        player_augment4: 0,
                        player_augment5: 0,
                        player_augment6: 0,
                        perks: None,
                    },
                ],
                teams: vec![TeamDto {
                    team_id: 100,
                    bans: vec![BanDto { champion_id: 238 }],
                }],
            },
        };

        let snap = aggregate_matches(&[sample]);
        assert_eq!(snap.patch, "15.24.1");
        let ranked = snap.tier_lists.get(&GameMode::RankedSolo).expect("ranked");
        assert_eq!(ranked.len(), 2);

        let ahri = snap
            .builds
            .get(&build_key(GameMode::RankedSolo, ChampionId(103), Some(Role::Mid)))
            .expect("ahri build");
        assert_eq!(ahri.items.boots, vec![ItemId(3020)]);
        assert_eq!(ahri.items.core.len(), 3);
        assert_eq!(ahri.matchups[0].opponent_id, ChampionId(517));
        assert!(ahri.matchups[0].win_rate > 50.0);
        assert!(ahri.matchups[0].delta.abs() < 1.0);
    }
}
