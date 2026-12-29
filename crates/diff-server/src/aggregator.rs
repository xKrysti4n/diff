//! Statistical Meta Aggregator implementing Lolalytics / DraftGap best practices:
//! - Bayesian Smoothing (Beta-Binomial prior `m = 30, p = 0.50`) for low-sample stability
//! - Role-normalized Z-score tiering (`S+` through `D`)
//! - `Delta 2` matchup advantage (`actual_smoothed_wr - expected_wr(A, B)`)
//! - Most-winning / Bayesian-scored Runes, Summoner Spells, Boots, Core/Situational Items & Augments

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use diff_types::{
    AugmentId, AugmentRarity, AugmentRecommendation, BuildAnalytics, ChampionBuild, ChampionId,
    GameMode, ItemBuildPath, ItemId, ItemSetStat, ItemSlotStat, ItemStack, MatchupEntry,
    MetaSnapshot, Role, RuneId, RunePageSetup, SkillKey, SpellPairStat, SummonerSpellId, Tier,
    TierListEntry, build_key,
};
use rusqlite::Connection;

use crate::riot_models::{
    MatchDto, MatchTimelineDto, map_queue_id, map_team_position, short_patch,
};

const BAYESIAN_PRIOR_GAMES: f32 = 30.0;
const BAYESIAN_PRIOR_WR: f32 = 0.50;
type ChampRoleKey = (GameMode, u32, Option<Role>);
const COMPLETED_BOOT_IDS: &[u32] = &[
    3006, 3009, 3020, 3047, 3111, 3158, 3005, 3170, 3171, 3172, 3173, 3174, 3175,
];
const ALL_BOOT_IDS: &[u32] = &[
    1001, 2422, 3006, 3009, 3020, 3047, 3111, 3158, 3005, 3170, 3171, 3172, 3173, 3174, 3175,
];
const TRINKET_IDS: &[u32] = &[3340, 3363, 3364, 3330, 2052];
const EPIC_COMPONENT_IDS: &[u32] = &[
    2508, // Fated Ashes
    3024, // Glacial Buckler
    3035, // Last Whisper
    3044, // Phage
    3051, // Hearthbound Axe
    3057, // Sheen
    3066, // Winged Moonplate
    3067, // Kindlegem
    3070, // Tear of the Goddess
    3076, // Bramble Vest
    3077, // Tiamat
    3082, // Warden's Mail
    3086, // Zeal
    3108, // Fiendish Codex
    3113, // Aether Wisp
    3114, // Forbidden Idol
    3123, // Executioner's Calling
    3133, // Caulfield's Warhammer
    3134, // Serrated Dirk
    3145, // Hextech Alternator
    3147, // Haunting Guise
    3155, // Hexdrinker
    3211, // Spectre's Cowl
    3801, // Crystalline Bracer
    3802, // Lost Chapter
    3803, // Catalyst of Aeons
    3865, 3866, 3867, // Support quest starters
    3916, // Oblivion Orb
    4630, // Blighting Jewel
    4632, // Verdant Barrier
    4642, // Bandleglass Mirror
    6029, // Ironspike Whip
    6660, // Bami's Cinder
    6670, // Noonquiver
    6690, // Rectrix
];

fn is_completed_core_item(item_id: u32) -> bool {
    item_id >= 2500
        && !ALL_BOOT_IDS.contains(&item_id)
        && !TRINKET_IDS.contains(&item_id)
        && !EPIC_COMPONENT_IDS.contains(&item_id)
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
    timeline_games: u32,
    rune_pages: HashMap<(u32, u32, Vec<u32>), (u32, u32)>,
    spells: HashMap<(u32, u32), (u32, u32)>,
    items: HashMap<u32, (u32, u32)>,
    /// Starting item sets from timeline (< 90s): Vec<(item_id, count)> -> (games, wins)
    starting_sets: HashMap<Vec<(u32, u8)>, (u32, u32)>,
    /// Early items from timeline (< 10m): item_id -> (games, wins, sum_minutes, time_samples)
    early_items: HashMap<u32, (u32, u32, u64, u32)>,
    /// Boots slot: Option<item_id> -> (games, wins, sum_minutes, time_samples)
    boots: HashMap<Option<u32>, (u32, u32, u64, u32)>,
    /// Completed item slots 1..5: item_id -> (games, wins, sum_minutes, time_samples)
    item_slots: [HashMap<u32, (u32, u32, u64, u32)>; 5],
    core_sets_with_boots: HashMap<Vec<u32>, (u32, u32)>,
    core_sets_no_boots: HashMap<Vec<u32>, (u32, u32)>,
    matchups: HashMap<u32, (u32, u32)>,
    augments: HashMap<u32, (u32, u32)>,
}

pub fn aggregate_from_db(conn: &Connection) -> Result<MetaSnapshot> {
    let mut stmt = conn.prepare("SELECT payload_json FROM match_samples")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;

    let mut matches = Vec::new();
    for row in rows {
        if let Ok(json) = row
            && let Ok(m) = serde_json::from_str::<MatchDto>(&json)
        {
            matches.push(m);
        }
    }

    let mut timelines: HashMap<String, MatchTimelineDto> = HashMap::new();
    if let Ok(mut t_stmt) = conn.prepare("SELECT match_id, payload_json FROM match_timelines")
        && let Ok(t_rows) = t_stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
    {
        for row in t_rows.flatten() {
            if let Ok(tl) = serde_json::from_str::<MatchTimelineDto>(&row.1) {
                timelines.insert(row.0, tl);
            }
        }
    }

    Ok(aggregate_matches_with_timelines(&matches, &timelines))
}

#[allow(dead_code)]
pub fn aggregate_matches(matches: &[MatchDto]) -> MetaSnapshot {
    aggregate_matches_with_timelines(matches, &HashMap::new())
}

/// Reconstruct chronological net item purchases `(item_id, timestamp_ms)` per `participant_id`,
/// properly undoing `ITEM_UNDO` events.
fn extract_timeline_purchases(timeline: &MatchTimelineDto) -> HashMap<u32, Vec<(u32, u64)>> {
    let mut by_participant: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
    for frame in &timeline.info.frames {
        for ev in &frame.events {
            if ev.participant_id == 0 {
                continue;
            }
            match ev.event_type.as_str() {
                "ITEM_PURCHASED" if ev.item_id > 0 && !TRINKET_IDS.contains(&ev.item_id) => {
                    by_participant
                        .entry(ev.participant_id)
                        .or_default()
                        .push((ev.item_id, ev.timestamp));
                }
                "ITEM_UNDO" if ev.before_id > 0 => {
                    if let Some(list) = by_participant.get_mut(&ev.participant_id)
                        && let Some(pos) = list.iter().rposition(|(id, _)| *id == ev.before_id)
                    {
                        list.remove(pos);
                    }
                }
                _ => {}
            }
        }
    }
    by_participant
}

pub fn aggregate_matches_with_timelines(
    matches: &[MatchDto],
    timelines: &HashMap<String, MatchTimelineDto>,
) -> MetaSnapshot {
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

        let tl_purchases = timelines
            .get(&m.metadata.match_id)
            .map(extract_timeline_purchases);

        for (p_idx, p) in m.info.participants.iter().enumerate() {
            let pid = if p.participant_id > 0 {
                p.participant_id
            } else {
                (p_idx + 1) as u32
            };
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

            if let Some(ref perks) = p.perks
                && perks.styles.len() >= 2
            {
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

            let final_items = p.items();
            let final_item_set: HashSet<u32> =
                final_items.iter().copied().filter(|&id| id > 0).collect();

            for item_id in final_items {
                if item_id > 0 && !TRINKET_IDS.contains(&item_id) {
                    let entry = acc.items.entry(item_id).or_default();
                    entry.0 += 1;
                    if p.win {
                        entry.1 += 1;
                    }
                }
            }

            let mut player_boot: Option<(u32, Option<u64>)> = None;
            let mut player_non_boots: Vec<(u32, Option<u64>)> = Vec::new();

            if let Some(purchases) = tl_purchases.as_ref().and_then(|map| map.get(&pid)) {
                acc.timeline_games += 1;

                // 1. Starting Item Set (< 90s)
                let mut start_counts: HashMap<u32, u8> = HashMap::new();
                for &(item_id, ts) in purchases {
                    if ts <= 90_000 {
                        *start_counts.entry(item_id).or_default() += 1;
                    }
                }
                if !start_counts.is_empty() {
                    let mut start_vec: Vec<(u32, u8)> = start_counts.into_iter().collect();
                    // Primary non-consumable first, then potions
                    start_vec.sort_by_key(|(id, _)| (matches!(id, 2003 | 2031 | 2033 | 2055), *id));
                    let e = acc.starting_sets.entry(start_vec).or_default();
                    e.0 += 1;
                    if p.win {
                        e.1 += 1;
                    }
                }

                // 2. Early Items (< 10 min)
                let mut seen_early: HashSet<u32> = HashSet::new();
                for &(item_id, ts) in purchases {
                    if ts <= 600_000 && seen_early.insert(item_id) {
                        let min = (ts / 60_000).max(1);
                        let e = acc.early_items.entry(item_id).or_default();
                        e.0 += 1;
                        if p.win {
                            e.1 += 1;
                        }
                        e.2 += min;
                        e.3 += 1;
                    }
                }

                // 3. True chronological Boots & Core Items (matched against final inventory)
                let mut seen_core: HashSet<u32> = HashSet::new();
                for &(item_id, ts) in purchases {
                    if COMPLETED_BOOT_IDS.contains(&item_id) && player_boot.is_none() {
                        player_boot = Some((item_id, Some((ts / 60_000).max(1))));
                    } else if final_item_set.contains(&item_id)
                        && is_completed_core_item(item_id)
                        && seen_core.insert(item_id)
                    {
                        player_non_boots.push((item_id, Some((ts / 60_000).max(1))));
                    }
                }
                // Include any final completed boot/item missed in timeline events
                if player_boot.is_none()
                    && let Some(&b) = final_items.iter().find(|id| ALL_BOOT_IDS.contains(id))
                {
                    player_boot = Some((b, None));
                }
            } else {
                // Fallback when Match-V5 Timeline hasn't been synced for this match yet:
                // Use real end-of-game inventory items (excluding trinkets/consumables/starters/components)
                for item_id in final_items {
                    if item_id == 0 || TRINKET_IDS.contains(&item_id) {
                        continue;
                    }
                    if ALL_BOOT_IDS.contains(&item_id) {
                        if player_boot.is_none() || COMPLETED_BOOT_IDS.contains(&item_id) {
                            player_boot = Some((item_id, None));
                        }
                    } else if is_completed_core_item(item_id) {
                        player_non_boots.push((item_id, None));
                    }
                }
            }

            let boot_entry = acc.boots.entry(player_boot.map(|(id, _)| id)).or_default();
            boot_entry.0 += 1;
            if p.win {
                boot_entry.1 += 1;
            }
            if let Some((_, Some(min))) = player_boot {
                boot_entry.2 += min;
                boot_entry.3 += 1;
            }

            for (slot_idx, &(item_id, min_opt)) in player_non_boots.iter().take(5).enumerate() {
                let slot_entry = acc.item_slots[slot_idx].entry(item_id).or_default();
                slot_entry.0 += 1;
                if p.win {
                    slot_entry.1 += 1;
                }
                if let Some(min) = min_opt {
                    slot_entry.2 += min;
                    slot_entry.3 += 1;
                }
            }

            if player_non_boots.len() >= 2 {
                let pair = vec![player_non_boots[0].0, player_non_boots[1].0];
                let e = acc.core_sets_no_boots.entry(pair).or_default();
                e.0 += 1;
                if p.win {
                    e.1 += 1;
                }
                if let Some((b, _)) = player_boot {
                    let pair_b = vec![player_non_boots[0].0, b];
                    let epb = acc.core_sets_with_boots.entry(pair_b).or_default();
                    epb.0 += 1;
                    if p.win {
                        epb.1 += 1;
                    }
                    let triple_b = vec![player_non_boots[0].0, b, player_non_boots[1].0];
                    let eb = acc.core_sets_with_boots.entry(triple_b).or_default();
                    eb.0 += 1;
                    if p.win {
                        eb.1 += 1;
                    }
                }
            }
            if player_non_boots.len() >= 3 {
                let triple = vec![
                    player_non_boots[0].0,
                    player_non_boots[1].0,
                    player_non_boots[2].0,
                ];
                let e = acc.core_sets_no_boots.entry(triple).or_default();
                e.0 += 1;
                if p.win {
                    e.1 += 1;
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
            if let Some(r) = role
                && let Some(opp) = m.info.participants.iter().find(|other| {
                    other.team_id != p.team_id && map_team_position(&other.team_position) == Some(r)
                })
            {
                let entry = acc.matchups.entry(opp.champion_id).or_default();
                entry.0 += 1;
                if p.win {
                    entry.1 += 1;
                }
            }
        }
    }

    // Precompute smoothed base win rates for Delta 2 matchup calculation
    let base_wrs: HashMap<(GameMode, u32, Option<Role>), f32> = accs
        .iter()
        .map(|(&k, acc)| {
            (
                k,
                bayesian_win_rate(acc.wins, acc.games, BAYESIAN_PRIOR_GAMES),
            )
        })
        .collect();

    // Group composite scores by (mode, role) for Z-score tiering
    let mut group_scores: HashMap<(GameMode, Option<Role>), Vec<f32>> = HashMap::new();
    let mut raw_scores: HashMap<ChampRoleKey, (f32, f32, f32, f32)> = HashMap::new();

    for (&(mode, cid, role), acc) in &accs {
        let total_m = (*mode_games.get(&mode).unwrap_or(&1)).max(1) as f32;
        let wr = base_wrs[&(mode, cid, role)];
        let pr = ((acc.games as f32 / total_m) * 100.0).min(100.0);
        let bans = *mode_bans.get(&(mode, cid)).unwrap_or(&0) as f32;
        let br = ((bans / total_m) * 100.0).min(100.0);

        let composite = wr * 0.75 + (pr + 1.0).ln() * 2.5 + br * 0.08;
        group_scores
            .entry((mode, role))
            .or_default()
            .push(composite);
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
        let z_score = (composite - mean) / std_dev;
        let tier = z_score_to_tier(z_score);
        let trend = z_score.round().clamp(-3.0, 3.0) as i8;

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

        // Top 3 hardest counters (most negative delta / lowest matchup win rate)
        let mut counter_candidates = matchups.clone();
        counter_candidates.sort_by(|a, b| {
            a.delta
                .total_cmp(&b.delta)
                .then_with(|| a.win_rate.total_cmp(&b.win_rate))
        });
        let counters: Vec<ChampionId> = counter_candidates
            .iter()
            .filter(|m| m.delta < 0.0 || m.win_rate < 50.0)
            .take(3)
            .map(|m| m.opponent_id)
            .collect();

        matchups.sort_by_key(|m| std::cmp::Reverse(m.matches));
        matchups.truncate(6);

        tier_lists.entry(mode).or_default().push(TierListEntry {
            champion_id: ChampionId(cid),
            role,
            tier,
            win_rate: wr,
            pick_rate: (pr * 10.0).round() / 10.0,
            ban_rate: (br * 10.0).round() / 10.0,
            matches: acc.games,
            counters,
            trend,
        });

        // Best rune page
        let runes = acc
            .rune_pages
            .iter()
            .max_by(|a, b| {
                let sa = bayesian_win_rate(a.1.1, a.1.0, 10.0) + (a.1.0 as f32).ln() * 1.5;
                let sb = bayesian_win_rate(b.1.1, b.1.0, 10.0) + (b.1.0 as f32).ln() * 1.5;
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
            .filter(|(id, _, _)| COMPLETED_BOOT_IDS.contains(id))
            .take(2)
            .map(|(id, _, _)| ItemId(*id))
            .collect();
        let non_boots: Vec<ItemId> = sorted_items
            .iter()
            .filter(|(id, _, _)| is_completed_core_item(*id))
            .map(|(id, _, _)| ItemId(*id))
            .collect();

        let timeline_core: Vec<ItemId> = acc
            .core_sets_no_boots
            .iter()
            .filter(|(items, _)| items.len() >= 3)
            .max_by_key(|(_, value)| value.0)
            .map(|(items, _)| items.iter().take(3).copied().map(ItemId).collect())
            .unwrap_or_default();
        let core = if timeline_core.len() == 3 {
            timeline_core
        } else {
            non_boots.iter().take(3).copied().collect()
        };
        let situational: Vec<ItemId> = non_boots
            .iter()
            .filter(|id| !core.contains(id))
            .take(3)
            .copied()
            .collect();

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
                    score: diff_core::augments::score_from_win_rate(awr),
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

        let champ_games = acc.games.max(1) as f32;
        let tl_games = acc.timeline_games.max(1) as f32;

        // Ranked summoner spell pairs
        let mut spell_stats: Vec<SpellPairStat> = acc
            .spells
            .iter()
            .map(|(&(s1, s2), &(g, w))| SpellPairStat {
                spells: [SummonerSpellId(s1), SummonerSpellId(s2)],
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / champ_games) * 1000.0).round() / 10.0,
                games: g,
            })
            .collect();
        spell_stats.sort_by_key(|s| std::cmp::Reverse(s.games));
        spell_stats.truncate(8);

        // Starting item sets (from timelines)
        let mut starting_sets: Vec<ItemSetStat> = acc
            .starting_sets
            .iter()
            .map(|(items_vec, &(g, w))| ItemSetStat {
                items: items_vec
                    .iter()
                    .map(|&(id, count)| ItemStack {
                        item_id: ItemId(id),
                        count,
                    })
                    .collect(),
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / tl_games) * 1000.0).round() / 10.0,
                games: g,
                with_boots: false,
            })
            .collect();
        starting_sets.sort_by_key(|s| std::cmp::Reverse(s.games));
        starting_sets.truncate(8);

        // Early items < 10m (from timelines)
        let mut early_items: Vec<ItemSlotStat> = acc
            .early_items
            .iter()
            .map(|(&id, &(g, w, sum_min, n_min))| ItemSlotStat {
                item_id: Some(ItemId(id)),
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / tl_games) * 1000.0).round() / 10.0,
                games: g,
                avg_time_min: if n_min > 0 {
                    Some((sum_min as f32 / n_min as f32).round() as u8)
                } else {
                    None
                },
            })
            .collect();
        early_items.sort_by_key(|s| std::cmp::Reverse(s.games));
        early_items.truncate(10);

        // Boots slot breakdown (including No Boots)
        let mut boot_stats: Vec<ItemSlotStat> = acc
            .boots
            .iter()
            .map(|(&opt_id, &(g, w, sum_min, n_min))| ItemSlotStat {
                item_id: opt_id.map(ItemId),
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / champ_games) * 1000.0).round() / 10.0,
                games: g,
                avg_time_min: if n_min > 0 {
                    Some((sum_min as f32 / n_min as f32).round() as u8)
                } else {
                    None
                },
            })
            .collect();
        boot_stats.sort_by_key(|s| std::cmp::Reverse(s.games));
        boot_stats.truncate(8);

        let build_slot_vec = |map: &HashMap<u32, (u32, u32, u64, u32)>| -> Vec<ItemSlotStat> {
            let mut v: Vec<ItemSlotStat> = map
                .iter()
                .map(|(&id, &(g, w, sum_min, n_min))| ItemSlotStat {
                    item_id: Some(ItemId(id)),
                    win_rate: bayesian_win_rate(w, g, 12.0),
                    pick_rate: ((g as f32 / champ_games) * 1000.0).round() / 10.0,
                    games: g,
                    avg_time_min: if n_min > 0 {
                        Some((sum_min as f32 / n_min as f32).round() as u8)
                    } else {
                        None
                    },
                })
                .collect();
            v.sort_by_key(|s| std::cmp::Reverse(s.games));
            v.truncate(10);
            v
        };

        let mut core_sets: Vec<ItemSetStat> = Vec::new();
        for (items_vec, &(g, w)) in &acc.core_sets_with_boots {
            core_sets.push(ItemSetStat {
                items: items_vec
                    .iter()
                    .map(|&id| ItemStack {
                        item_id: ItemId(id),
                        count: 1,
                    })
                    .collect(),
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / champ_games) * 1000.0).round() / 10.0,
                games: g,
                with_boots: true,
            });
        }
        for (items_vec, &(g, w)) in &acc.core_sets_no_boots {
            core_sets.push(ItemSetStat {
                items: items_vec
                    .iter()
                    .map(|&id| ItemStack {
                        item_id: ItemId(id),
                        count: 1,
                    })
                    .collect(),
                win_rate: bayesian_win_rate(w, g, 12.0),
                pick_rate: ((g as f32 / champ_games) * 1000.0).round() / 10.0,
                games: g,
                with_boots: false,
            });
        }
        core_sets.sort_by_key(|s| std::cmp::Reverse(s.games));
        core_sets.truncate(24);

        let top_starter: Vec<ItemId> = starting_sets
            .first()
            .map(|s| s.items.iter().map(|i| i.item_id).collect())
            .unwrap_or_default();

        let analytics = BuildAnalytics {
            total_games: acc.games,
            summoner_spells: spell_stats,
            starting_sets,
            early_items,
            core_sets,
            boots: boot_stats,
            item_1: build_slot_vec(&acc.item_slots[0]),
            item_2: build_slot_vec(&acc.item_slots[1]),
            item_3: build_slot_vec(&acc.item_slots[2]),
            item_4: build_slot_vec(&acc.item_slots[3]),
            item_5: build_slot_vec(&acc.item_slots[4]),
        };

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
                    starter: top_starter,
                    boots,
                    core,
                    situational,
                },
                matchups,
                augments,
                analytics,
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
                score: diff_core::augments::score_from_win_rate(awr),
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
                        participant_id: 1,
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
                        participant_id: 2,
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
            .get(&build_key(
                GameMode::RankedSolo,
                ChampionId(103),
                Some(Role::Mid),
            ))
            .expect("ahri build");
        assert_eq!(ahri.items.boots, vec![ItemId(3020)]);
        assert_eq!(ahri.items.core.len(), 3);
        assert_eq!(ahri.matchups[0].opponent_id, ChampionId(517));
        assert!(ahri.matchups[0].win_rate > 50.0);
        assert!(ahri.matchups[0].delta.abs() < 1.0);
    }

    #[test]
    fn aram_mayhem_core_uses_chronological_timeline_triple() {
        let match_id = "EUW1_2400_1".to_string();
        let sample = MatchDto {
            metadata: MatchMetadata {
                match_id: match_id.clone(),
                participants: vec![],
            },
            info: MatchInfo {
                game_duration: 1200,
                game_version: "16.24.1".into(),
                queue_id: 2400,
                participants: vec![ParticipantDto {
                    participant_id: 1,
                    champion_id: 8,
                    team_id: 100,
                    team_position: String::new(),
                    win: true,
                    summoner1_id: 4,
                    summoner2_id: 32,
                    item0: 3020,
                    item1: 3084,
                    item2: 4633,
                    item3: 3065,
                    item4: 3089,
                    item5: 0,
                    player_augment1: 0,
                    player_augment2: 0,
                    player_augment3: 0,
                    player_augment4: 0,
                    player_augment5: 0,
                    player_augment6: 0,
                    perks: None,
                }],
                teams: vec![],
            },
        };
        let purchase = |timestamp: u64, item_id: u32| TimelineEventDto {
            event_type: "ITEM_PURCHASED".into(),
            timestamp,
            participant_id: 1,
            item_id,
            before_id: 0,
            after_id: 0,
        };
        let timeline = MatchTimelineDto {
            metadata: MatchMetadata {
                match_id: match_id.clone(),
                participants: vec![],
            },
            info: TimelineInfoDto {
                frames: vec![TimelineFrameDto {
                    events: vec![
                        purchase(1_000, 1052),
                        purchase(1_500, 3112),
                        purchase(200_000, 3020),
                        purchase(300_000, 3084),
                        purchase(500_000, 4633),
                        purchase(700_000, 3065),
                    ],
                }],
            },
        };
        let mut timelines = HashMap::new();
        timelines.insert(match_id, timeline);

        let snap = aggregate_matches_with_timelines(&[sample], &timelines);
        let build = snap
            .builds
            .get(&build_key(GameMode::AramMayhem, ChampionId(8), None))
            .expect("mayhem build");
        assert_eq!(
            build.items.core,
            vec![ItemId(3084), ItemId(4633), ItemId(3065)]
        );
        assert_eq!(build.items.starter, vec![ItemId(1052), ItemId(3112)]);
        assert_eq!(build.items.situational, vec![ItemId(3089)]);
        assert!(
            build.analytics.core_sets.iter().any(|set| {
                let ids: Vec<ItemId> = set.items.iter().map(|stack| stack.item_id).collect();
                ids == vec![ItemId(3084), ItemId(4633), ItemId(3065)]
            }),
            "timeline core set should be present"
        );
    }
}
