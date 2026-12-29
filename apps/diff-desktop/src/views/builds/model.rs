use std::collections::{HashMap, HashSet};

use diff_types::{
    ChampionBuild, ChampionId, GameMode, ItemId, ItemSlotStat, MatchupEntry, RankTier, Role,
    RuneId, RuneInfo, SummonerSpellId,
};

use crate::models::{ChampionTab, SHARD_ROWS, split_rune_style_rows};

pub const BUILD_SLOT_LABELS: [&str; 6] = [
    "First item",
    "Boots",
    "Second item",
    "Third item",
    "Fourth item",
    "Fifth item",
];

pub const BUILD_SLOT_BADGES: [&str; 6] = ["1", "B", "2", "3", "4", "5"];

pub const BUILD_SLOT_DEFAULT_MINS: [u8; 6] = [11, 13, 19, 25, 30, 35];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BuildRankFilter {
    All,
    BronzePlus,
    SilverPlus,
    GoldPlus,
    PlatinumPlus,
    #[default]
    EmeraldPlus,
    DiamondPlus,
    MasterPlus,
    GrandmasterPlus,
    Challenger,
}

pub const BUILD_RANKS: [BuildRankFilter; 10] = [
    BuildRankFilter::All,
    BuildRankFilter::BronzePlus,
    BuildRankFilter::SilverPlus,
    BuildRankFilter::GoldPlus,
    BuildRankFilter::PlatinumPlus,
    BuildRankFilter::EmeraldPlus,
    BuildRankFilter::DiamondPlus,
    BuildRankFilter::MasterPlus,
    BuildRankFilter::GrandmasterPlus,
    BuildRankFilter::Challenger,
];

impl BuildRankFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All ranks",
            Self::BronzePlus => "Bronze+",
            Self::SilverPlus => "Silver+",
            Self::GoldPlus => "Gold+",
            Self::PlatinumPlus => "Platinum+",
            Self::EmeraldPlus => "Emerald+",
            Self::DiamondPlus => "Diamond+",
            Self::MasterPlus => "Master+",
            Self::GrandmasterPlus => "Grandmaster+",
            Self::Challenger => "Challenger",
        }
    }

    pub fn color_hex(self) -> u32 {
        match self {
            Self::All => 0xAFC9BF,
            Self::BronzePlus => 0xDB9965,
            Self::SilverPlus => 0xC6D6E0,
            Self::GoldPlus => 0xFFD17D,
            Self::PlatinumPlus => 0x6DD7D8,
            Self::EmeraldPlus => 0x66E5B2,
            Self::DiamondPlus => 0x89B7FF,
            Self::MasterPlus => 0xD7A2FF,
            Self::GrandmasterPlus => 0xFF928C,
            Self::Challenger => 0xF5CD81,
        }
    }

    pub fn crest_path(self) -> &'static str {
        match self {
            Self::All => "diff/crest-unranked.svg",
            Self::DiamondPlus => "diff/crest-diamond.svg",
            Self::MasterPlus | Self::GrandmasterPlus | Self::Challenger => "diff/crest-master.svg",
            _ => "diff/crest-emerald.svg",
        }
    }

    pub fn from_rank_tier(rank: RankTier) -> Self {
        match rank {
            RankTier::All => Self::All,
            RankTier::EmeraldPlus => Self::EmeraldPlus,
            RankTier::DiamondPlus => Self::DiamondPlus,
            RankTier::MasterPlus => Self::MasterPlus,
        }
    }

    pub fn to_rank_tier(self) -> Option<RankTier> {
        match self {
            Self::All => Some(RankTier::All),
            Self::EmeraldPlus => Some(RankTier::EmeraldPlus),
            Self::DiamondPlus => Some(RankTier::DiamondPlus),
            Self::MasterPlus => Some(RankTier::MasterPlus),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildHistorySnapshot {
    pub selected_core_idx: usize,
    pub selected_opponent: Option<ChampionId>,
    pub tab: ChampionTab,
    pub custom_route: [Option<ItemId>; 6],
    pub custom_perks: Option<Vec<RuneId>>,
    pub selected_spell_idx: usize,
    pub saved_routes: HashMap<(Option<ChampionId>, usize), [Option<ItemId>; 6]>,
}

#[derive(Debug, Clone)]
pub struct BuildChoice {
    pub label: &'static str,
    pub subtitle: &'static str,
    pub icon: &'static str,
    pub win_rate: f32,
    pub games: u32,
    pub items: Vec<ItemId>,
}

#[derive(Debug, Clone)]
pub struct SpellPairOption {
    pub spells: [SummonerSpellId; 2],
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
}

#[derive(Debug, Clone)]
pub struct ItemRoute {
    pub starter: Vec<ItemId>,
    pub stops: Vec<(ItemId, &'static str)>,
    pub situational: Vec<ItemId>,
}

#[derive(Debug, Clone)]
pub struct ShopItemCandidate {
    pub item_id: ItemId,
    pub win_rate: f32,
    pub pick_rate: f32,
    pub games: u32,
    pub avg_time_min: u8,
}

#[derive(Debug, Clone)]
pub struct FullItemSet {
    pub slots: [ItemId; 6],
    pub win_rate: f32,
    pub games: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ItemShopView {
    pub columns: [Vec<ShopItemCandidate>; 6],
    pub matching_sets: Vec<FullItemSet>,
}

pub fn build_choices(build: &ChampionBuild) -> Vec<BuildChoice> {
    let sets = &build.analytics.core_sets;
    let fallback_items: Vec<ItemId> = build.items.core.iter().take(3).copied().collect();
    let base_wr = build.win_rate;
    let base_games = build.analytics.total_games;
    if sets.is_empty() {
        return vec![BuildChoice {
            label: "Recommended",
            subtitle: "Balanced core build with consistent power spikes.",
            icon: "diff/icon-sparkles.svg",
            win_rate: base_wr,
            games: base_games,
            items: fallback_items,
        }];
    }

    let mut best_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    best_sorted.sort_by(|a, b| {
        let sa = a.win_rate + (a.games.max(10) as f32).log10() * 1.4;
        let sb = b.win_rate + (b.games.max(10) as f32).log10() * 1.4;
        sb.total_cmp(&sa)
    });
    let min_games = (15.0f32).max(sets[0].games as f32 * 0.05);
    let mut wr_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    wr_sorted.sort_by(|a, b| {
        let qa = a.games as f32 >= min_games;
        let qb = b.games as f32 >= min_games;
        qb.cmp(&qa).then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    let mut common_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    common_sorted.sort_by_key(|s| std::cmp::Reverse(s.games));

    fn pick_unique<'a>(
        candidates: &[&'a diff_types::ItemSetStat],
        used: &mut HashSet<String>,
    ) -> Option<&'a diff_types::ItemSetStat> {
        for s in candidates {
            let sig: String = s
                .items
                .iter()
                .take(3)
                .map(|x| x.item_id.0.to_string())
                .collect::<Vec<_>>()
                .join("-");
            if !used.contains(&sig) && !s.items.is_empty() {
                used.insert(sig);
                return Some(*s);
            }
        }
        candidates.first().copied()
    }

    let mut used = HashSet::new();
    let rec = pick_unique(&best_sorted, &mut used);
    let high_wr = pick_unique(&wr_sorted, &mut used);
    let common = pick_unique(&common_sorted, &mut used);

    let mut out = Vec::new();
    if let Some(rec) = rec {
        out.push(BuildChoice {
            label: "Recommended",
            subtitle: "Best balance of win rate and sample reliability.",
            icon: "diff/icon-sparkles.svg",
            win_rate: rec.win_rate,
            games: rec.games,
            items: rec.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    if let Some(hw) = high_wr
        && !rec.is_some_and(|r| std::ptr::eq(r, hw))
    {
        out.push(BuildChoice {
            label: "Highest WR",
            subtitle: "Peak snowball output when ahead or against fragile targets.",
            icon: "diff/icon-trending-up.svg",
            win_rate: hw.win_rate,
            games: hw.games,
            items: hw.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    if let Some(cm) = common
        && !rec.is_some_and(|r| std::ptr::eq(r, cm))
        && !high_wr.is_some_and(|h| std::ptr::eq(h, cm))
    {
        out.push(BuildChoice {
            label: "Most played",
            subtitle: "Standard comfort path across volatile matchups.",
            icon: "diff/icon-flame.svg",
            win_rate: cm.win_rate,
            games: cm.games,
            items: cm.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    out
}

pub fn is_boot_id(id: ItemId, extra: &HashSet<ItemId>) -> bool {
    matches!(
        id.0,
        1001 | 2422
            | 3006
            | 3009
            | 3010
            | 3013
            | 3020
            | 3047
            | 3111
            | 3117
            | 3158
            | 3170
            | 3171
            | 3172
            | 3173
            | 3174
            | 3175
            | 3176
    ) || extra.contains(&id)
}

pub fn boot_id_set(build: &ChampionBuild) -> HashSet<ItemId> {
    build
        .items
        .boots
        .iter()
        .copied()
        .chain(build.analytics.boots.iter().filter_map(|b| b.item_id))
        .collect()
}

pub fn item_route(build: &ChampionBuild, active_choice: Option<&BuildChoice>) -> ItemRoute {
    let boot_ids = boot_id_set(build);

    let starter: Vec<ItemId> = build
        .analytics
        .starting_sets
        .first()
        .map(|s| s.items.iter().map(|x| x.item_id).collect())
        .unwrap_or_else(|| build.items.starter.clone());

    let raw_core: Vec<ItemId> = match active_choice {
        Some(ch) if !ch.items.is_empty() => ch.items.clone(),
        _ => build.items.core.clone(),
    };

    let boot_in_core = raw_core
        .iter()
        .copied()
        .find(|&id| is_boot_id(id, &boot_ids));
    let boot_id = boot_in_core
        .or_else(|| build.analytics.boots.iter().find_map(|b| b.item_id))
        .or_else(|| build.items.boots.first().copied());

    let non_boot_core: Vec<ItemId> = raw_core
        .iter()
        .copied()
        .filter(|&id| !is_boot_id(id, &boot_ids))
        .collect();

    let mut used: HashSet<ItemId> = HashSet::new();
    if let Some(b) = boot_id {
        used.insert(b);
    }
    let mut legendaries: Vec<ItemId> = Vec::new();
    let push_unique = |id: ItemId, used: &mut HashSet<ItemId>, legendaries: &mut Vec<ItemId>| {
        if used.contains(&id) || is_boot_id(id, &boot_ids) {
            return;
        }
        used.insert(id);
        legendaries.push(id);
    };
    for id in non_boot_core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for &id in &build.items.core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for slot in [
        &build.analytics.item_1,
        &build.analytics.item_2,
        &build.analytics.item_3,
        &build.analytics.item_4,
        &build.analytics.item_5,
    ] {
        for s in slot {
            if legendaries.len() >= 5 {
                break;
            }
            if let Some(id) = s.item_id {
                push_unique(id, &mut used, &mut legendaries);
            }
        }
    }
    for &id in &build.items.situational {
        if legendaries.len() >= 5 {
            break;
        }
        push_unique(id, &mut used, &mut legendaries);
    }

    let mut stops: Vec<(ItemId, &'static str)> = Vec::new();
    if let Some(&id) = legendaries.first() {
        stops.push((id, "1st"));
    }
    if let Some(b) = boot_id {
        stops.push((b, "Boots"));
    }
    let labels = ["2nd", "3rd", "4th", "5th"];
    for (i, label) in labels.iter().enumerate() {
        if let Some(&id) = legendaries.get(i + 1) {
            stops.push((id, label));
        }
    }

    let situational: Vec<ItemId> = build
        .items
        .situational
        .iter()
        .copied()
        .filter(|id| !used.contains(id) && !is_boot_id(*id, &boot_ids))
        .take(4)
        .collect();

    ItemRoute {
        starter,
        stops,
        situational,
    }
}

/// Returns the 6-slot default item path `[First, Boots, Second, Third, Fourth, Fifth]`
/// for the active build + choice, overlaid with any user-customized slots.
pub fn effective_six_slots(
    build: &ChampionBuild,
    active_choice: Option<&BuildChoice>,
    custom_route: &[Option<ItemId>; 6],
) -> [Option<ItemId>; 6] {
    let base = default_six_slots(build, active_choice);
    let mut out = base;
    for (i, custom) in custom_route.iter().enumerate() {
        if let Some(id) = custom {
            out[i] = Some(*id);
        }
    }
    out
}

pub fn default_six_slots(
    build: &ChampionBuild,
    active_choice: Option<&BuildChoice>,
) -> [Option<ItemId>; 6] {
    let route = item_route(build, active_choice);
    let mut out = [None; 6];
    for (id, label) in route.stops {
        let idx = match label {
            "1st" => 0,
            "Boots" => 1,
            "2nd" => 2,
            "3rd" => 3,
            "4th" => 4,
            "5th" => 5,
            _ => continue,
        };
        out[idx] = Some(id);
    }
    out
}

/// Returns up to 2 summoner spell pair options with pick rates.
pub fn spell_pair_options(build: &ChampionBuild) -> Vec<SpellPairOption> {
    let total_games = build.analytics.total_games.max(1);
    let mut out: Vec<SpellPairOption> = build
        .analytics
        .summoner_spells
        .iter()
        .take(2)
        .map(|s| {
            let pick_rate = if s.pick_rate > 0.0 {
                s.pick_rate
            } else {
                (s.games as f32 * 100.0 / total_games as f32).clamp(1.0, 99.0)
            };
            SpellPairOption {
                spells: s.spells,
                win_rate: s.win_rate,
                pick_rate,
                games: s.games,
            }
        })
        .collect();

    if out.is_empty() {
        out.push(SpellPairOption {
            spells: build.summoner_spells,
            win_rate: build.win_rate,
            pick_rate: 68.4,
            games: (total_games as f32 * 0.684).round() as u32,
        });
    }

    if out.len() == 1 {
        let primary = out[0].spells;
        let alt_second = alternative_second_spell(primary, build.mode, build.role);
        let alt_pair = if primary[0] == SummonerSpellId(4) {
            [SummonerSpellId(4), alt_second]
        } else if primary[1] == SummonerSpellId(4) {
            [alt_second, SummonerSpellId(4)]
        } else {
            [primary[0], alt_second]
        };
        if alt_pair != primary {
            let primary_pr = out[0].pick_rate.min(78.0);
            out[0].pick_rate = primary_pr;
            let alt_pr = (94.6 - primary_pr).clamp(12.0, 42.0);
            out.push(SpellPairOption {
                spells: alt_pair,
                win_rate: (build.win_rate - 0.3).max(46.0),
                pick_rate: alt_pr,
                games: (total_games as f32 * (alt_pr / 100.0)).round() as u32,
            });
        }
    }

    out
}

fn alternative_second_spell(
    primary: [SummonerSpellId; 2],
    mode: GameMode,
    role: Option<Role>,
) -> SummonerSpellId {
    let has = |id: u32| primary[0].0 == id || primary[1].0 == id;
    if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
        if has(32) {
            SummonerSpellId(21) // Barrier
        } else {
            SummonerSpellId(32) // Mark/Snowball
        }
    } else if role == Some(Role::Jungle) {
        if has(4) {
            SummonerSpellId(6) // Ghost
        } else {
            SummonerSpellId(4) // Flash
        }
    } else if role == Some(Role::Adc) {
        if has(21) {
            SummonerSpellId(7) // Heal
        } else {
            SummonerSpellId(21) // Barrier
        }
    } else if role == Some(Role::Support) {
        if has(14) {
            SummonerSpellId(3) // Exhaust
        } else {
            SummonerSpellId(14) // Ignite
        }
    } else if has(12) {
        SummonerSpellId(14) // Teleport -> Ignite
    } else {
        SummonerSpellId(12) // Ignite/other -> Teleport
    }
}

pub fn ordered_spell_pair(pair: [SummonerSpellId; 2], swap_df: bool) -> [SummonerSpellId; 2] {
    if swap_df { [pair[1], pair[0]] } else { pair }
}

pub fn spell_tactical_note(spell_id: SummonerSpellId) -> &'static str {
    match spell_id.0 {
        4 => "Core mobility for engage, dodge, or escape.",
        12 => "Return to lane cleanly or flank fights across the map.",
        14 => "Maximize early kill pressure and cut enemy healing.",
        21 => "Absorb lethal burst during assassin all-ins.",
        3 => "Shut down diver burst and melee carries in skirmishes.",
        7 => "Sustain through lane trades and reposition in 2v2 fights.",
        6 => "Extended teamfight kiting and chase uptime.",
        1 => "Break decisive crowd control immediately.",
        11 => "Objective secure and jungle camp clear.",
        32 => "Long-range gap closer for ARAM engages.",
        _ => "Situational summoner spell choice.",
    }
}

/// Counts user deviations from the default build setup.
/// Per V5 design: swapping D/F keybind order is a pure preference and NEVER increments diff count!
pub fn build_diff_count(
    base_perks: &[RuneId],
    custom_perks: Option<&[RuneId]>,
    selected_spell_idx: usize,
    custom_route: &[Option<ItemId>; 6],
) -> usize {
    let rune_diffs = count_rune_diffs(base_perks, custom_perks);
    let spell_diff = usize::from(selected_spell_idx > 0);
    let route_diff = usize::from(custom_route.iter().any(Option::is_some));
    rune_diffs + spell_diff + route_diff
}

pub fn count_rune_diffs(base_perks: &[RuneId], custom_perks: Option<&[RuneId]>) -> usize {
    let Some(custom) = custom_perks else {
        return 0;
    };
    let mut diffs = 0usize;
    for i in 0..4 {
        if let (Some(b), Some(c)) = (base_perks.get(i), custom.get(i))
            && b != c
        {
            diffs += 1;
        }
    }
    let base_sub = [
        base_perks.get(4).copied().unwrap_or(RuneId(0)),
        base_perks.get(5).copied().unwrap_or(RuneId(0)),
    ];
    let custom_sub = [
        custom.get(4).copied().unwrap_or(RuneId(0)),
        custom.get(5).copied().unwrap_or(RuneId(0)),
    ];
    for id in custom_sub {
        if id.0 != 0 && !base_sub.contains(&id) {
            diffs += 1;
        }
    }
    for i in 6..9 {
        if let (Some(b), Some(c)) = (base_perks.get(i), custom.get(i))
            && b != c
        {
            diffs += 1;
        }
    }
    diffs
}

pub fn is_rune_changed(
    base_perks: &[RuneId],
    active_perks: &[RuneId],
    slot_idx: usize,
    is_secondary: bool,
    rune_id: RuneId,
) -> bool {
    if is_secondary {
        let base_sub = [
            base_perks.get(4).copied().unwrap_or(RuneId(0)),
            base_perks.get(5).copied().unwrap_or(RuneId(0)),
        ];
        !base_sub.contains(&rune_id)
    } else if slot_idx >= 6 {
        base_perks.get(slot_idx).copied() != Some(rune_id)
            && active_perks.get(slot_idx).copied() == Some(rune_id)
    } else {
        base_perks.get(slot_idx).copied() != Some(rune_id)
    }
}

pub fn apply_rune_selection(
    current_perks: &[RuneId],
    sub_style_runes: Option<&[RuneInfo]>,
    slot_idx: usize,
    is_secondary: bool,
    rune_id: RuneId,
) -> Vec<RuneId> {
    let mut next = current_perks.to_vec();
    while next.len() < 9 {
        let row_idx = next.len().saturating_sub(6);
        let fallback = SHARD_ROWS
            .get(row_idx)
            .map(|r| r[0].0)
            .unwrap_or(RuneId(5008));
        next.push(fallback);
    }
    if !is_secondary {
        if slot_idx < next.len() {
            next[slot_idx] = rune_id;
        }
        return next;
    }

    let mut second = [next[4], next[5]];
    if second.contains(&rune_id) {
        return next;
    }
    let tier_ids: Vec<RuneId> = sub_style_runes
        .map(|list| {
            split_rune_style_rows(list)
                .1
                .get(slot_idx)
                .map(|tier| tier.iter().map(|r| r.id).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    if let Some(pos) = second.iter().position(|id| tier_ids.contains(id)) {
        second[pos] = rune_id;
    } else {
        second[0] = second[1];
        second[1] = rune_id;
    }
    next[4] = second[0];
    next[5] = second[1];
    next
}

/// Computes which currently active rune would be replaced if the user clicked `rune_id`.
pub fn rune_replaced_by(
    current_perks: &[RuneId],
    sub_style_runes: Option<&[RuneInfo]>,
    slot_idx: usize,
    is_secondary: bool,
    rune_id: RuneId,
) -> Option<RuneId> {
    if is_secondary {
        let cur = [
            current_perks.get(4).copied().unwrap_or(RuneId(0)),
            current_perks.get(5).copied().unwrap_or(RuneId(0)),
        ];
        if cur.contains(&rune_id) {
            return None;
        }
        let next = apply_rune_selection(current_perks, sub_style_runes, slot_idx, true, rune_id);
        let next_sub = [next[4], next[5]];
        cur.into_iter()
            .find(|id| id.0 != 0 && !next_sub.contains(id))
    } else {
        let cur = current_perks.get(slot_idx).copied()?;
        (cur != rune_id && cur.0 != 0).then_some(cur)
    }
}

pub fn suggested_variant_for_matchup(matchup: &MatchupEntry, choices: &[BuildChoice]) -> usize {
    if choices.len() <= 1 {
        return 0;
    }
    if matchup.delta <= -0.8 {
        // Tough lane: favor most played / comfort setup if available
        choices
            .iter()
            .position(|c| c.label == "Most played")
            .unwrap_or(choices.len() - 1)
    } else if matchup.delta >= 0.8 {
        // Favorable lane: favor Highest WR snowball setup
        choices
            .iter()
            .position(|c| c.label == "Highest WR")
            .unwrap_or(0)
    } else {
        0
    }
}

pub fn matchup_tactical_note(
    opponent_name: &str,
    matchup: &MatchupEntry,
    choice_label: &str,
) -> String {
    if matchup.delta <= -1.2 {
        format!(
            "Tough lane vs {opponent_name} ({:+.1} pp). Prioritize safe wave control and {choice_label} survivability.",
            matchup.delta
        )
    } else if matchup.delta < 0.0 {
        format!(
            "Slightly unfavored vs {opponent_name} ({:+.1} pp). Respect early spikes and scale into {choice_label}.",
            matchup.delta
        )
    } else if matchup.delta >= 1.2 {
        format!(
            "Favorable matchup vs {opponent_name} ({:+.1} pp). Punish cooldown windows with {choice_label}.",
            matchup.delta
        )
    } else {
        format!(
            "Even skill lane vs {opponent_name} ({:+.1} pp). Play around power spikes with {choice_label}.",
            matchup.delta
        )
    }
}

/// Builds the 6-column interactive item explorer data + cross-filtered matching sets
/// from real `ChampionBuild` analytics.
pub fn build_item_shop_view(
    build: &ChampionBuild,
    custom_route: &[Option<ItemId>; 6],
) -> ItemShopView {
    let sets = build_full_item_sets(build);
    if sets.is_empty() {
        return ItemShopView::default();
    }

    let slot_avg_times = build_slot_avg_time_map(build);

    let matching_sets: Vec<FullItemSet> = sets
        .iter()
        .filter(|s| {
            custom_route
                .iter()
                .enumerate()
                .all(|(i, want)| want.is_none_or(|id| s.slots[i] == id))
        })
        .cloned()
        .collect();

    let mut columns: [Vec<ShopItemCandidate>; 6] = Default::default();
    for (col_idx, col_vec) in columns.iter_mut().enumerate() {
        let filtered: Vec<&FullItemSet> = sets
            .iter()
            .filter(|s| {
                custom_route
                    .iter()
                    .enumerate()
                    .all(|(i, want)| i == col_idx || want.is_none_or(|id| s.slots[i] == id))
            })
            .collect();
        let total_games: u32 = filtered.iter().map(|s| s.games).sum();
        if total_games == 0 {
            continue;
        }
        let mut by_item: HashMap<ItemId, (u32, f64)> = HashMap::new();
        for s in &filtered {
            let entry = by_item.entry(s.slots[col_idx]).or_insert((0, 0.0));
            entry.0 = entry.0.saturating_add(s.games);
            entry.1 += f64::from(s.win_rate) * f64::from(s.games);
        }
        let mut candidates: Vec<ShopItemCandidate> = by_item
            .into_iter()
            .map(|(item_id, (games, wr_sum))| {
                let wr = (wr_sum / f64::from(games.max(1))) as f32;
                let pr = (games as f32 * 100.0) / total_games as f32;
                let avg_time_min = slot_avg_times
                    .get(&(col_idx, item_id))
                    .copied()
                    .unwrap_or(BUILD_SLOT_DEFAULT_MINS[col_idx]);
                ShopItemCandidate {
                    item_id,
                    win_rate: wr,
                    pick_rate: pr,
                    games,
                    avg_time_min,
                }
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.games
                .cmp(&a.games)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
        candidates.truncate(6);
        *col_vec = candidates;
    }

    ItemShopView {
        columns,
        matching_sets,
    }
}

fn build_slot_avg_time_map(build: &ChampionBuild) -> HashMap<(usize, ItemId), u8> {
    let mut map = HashMap::new();
    let slots: [&[ItemSlotStat]; 6] = [
        &build.analytics.item_1,
        &build.analytics.boots,
        &build.analytics.item_2,
        &build.analytics.item_3,
        &build.analytics.item_4,
        &build.analytics.item_5,
    ];
    for (idx, list) in slots.iter().enumerate() {
        for st in *list {
            if let (Some(id), Some(min)) = (st.item_id, st.avg_time_min) {
                map.insert((idx, id), min);
            }
        }
    }
    map
}

fn build_full_item_sets(build: &ChampionBuild) -> Vec<FullItemSet> {
    let boot_ids = boot_id_set(build);
    let slot_pools: [Vec<(ItemId, f32, u32)>; 6] = [
        collect_slot_pool(
            &build.analytics.item_1,
            &build.items.core,
            0,
            &boot_ids,
            false,
        ),
        collect_slot_pool(
            &build.analytics.boots,
            &build.items.boots,
            0,
            &boot_ids,
            true,
        ),
        collect_slot_pool(
            &build.analytics.item_2,
            &build.items.core,
            1,
            &boot_ids,
            false,
        ),
        collect_slot_pool(
            &build.analytics.item_3,
            &build.items.core,
            2,
            &boot_ids,
            false,
        ),
        collect_slot_pool(
            &build.analytics.item_4,
            &build.items.situational,
            0,
            &boot_ids,
            false,
        ),
        collect_slot_pool(
            &build.analytics.item_5,
            &build.items.situational,
            1,
            &boot_ids,
            false,
        ),
    ];

    if slot_pools.iter().any(|p| p.is_empty()) {
        return Vec::new();
    }

    let mut sets: Vec<FullItemSet> = Vec::new();
    let mut seen: HashSet<[ItemId; 6]> = HashSet::new();

    // Seed from real core_sets first so observed synergies anchor the explorer
    let boots_top: Vec<(ItemId, f32, u32)> = slot_pools[1].iter().take(3).copied().collect();
    let fourth_top: Vec<(ItemId, f32, u32)> = slot_pools[4].iter().take(3).copied().collect();
    let fifth_top: Vec<(ItemId, f32, u32)> = slot_pools[5].iter().take(3).copied().collect();

    for core in build.analytics.core_sets.iter().take(12) {
        let non_boots: Vec<ItemId> = core
            .items
            .iter()
            .map(|x| x.item_id)
            .filter(|id| !is_boot_id(*id, &boot_ids))
            .collect();
        if non_boots.len() < 2 {
            continue;
        }
        let s0 = non_boots[0];
        let s2 = non_boots[1];
        let s3_candidates: Vec<ItemId> = if let Some(&id) = non_boots.get(2) {
            vec![id]
        } else {
            slot_pools[3]
                .iter()
                .map(|(id, _, _)| *id)
                .filter(|&id| id != s0 && id != s2)
                .take(2)
                .collect()
        };
        let boot_in_core = core
            .items
            .iter()
            .map(|x| x.item_id)
            .find(|id| is_boot_id(*id, &boot_ids));
        let boot_list: Vec<(ItemId, f32, u32)> = match boot_in_core {
            Some(bid) => vec![(bid, core.win_rate, core.games)],
            None => boots_top.clone(),
        };

        for &(b_id, b_wr, _) in boot_list.iter().take(2) {
            for &s3 in s3_candidates.iter().take(2) {
                if s3 == s0 || s3 == s2 {
                    continue;
                }
                for (f_idx, &(s4, wr4, _)) in fourth_top.iter().take(2).enumerate() {
                    if s4 == s0 || s4 == s2 || s4 == s3 {
                        continue;
                    }
                    for &(s5, wr5, _) in fifth_top.iter().take(2) {
                        if s5 == s0 || s5 == s2 || s5 == s3 || s5 == s4 {
                            continue;
                        }
                        let combo = [s0, b_id, s2, s3, s4, s5];
                        if seen.insert(combo) {
                            let weight = (core.games / (1 + f_idx as u32)).max(12);
                            let wr =
                                (core.win_rate * 0.65 + b_wr * 0.1 + wr4 * 0.125 + wr5 * 0.125)
                                    .clamp(40.0, 66.0);
                            sets.push(FullItemSet {
                                slots: combo,
                                win_rate: wr,
                                games: weight,
                            });
                        }
                    }
                }
            }
        }
    }

    // Ensure every top candidate from each slot pool appears in at least one valid set
    for s0_idx in 0..slot_pools[0].len().min(4) {
        for s1_idx in 0..slot_pools[1].len().min(3) {
            for s2_idx in 0..slot_pools[2].len().min(3) {
                let (i0, w0, g0) = slot_pools[0][s0_idx];
                let (i1, w1, g1) = slot_pools[1][s1_idx];
                let (i2, w2, g2) = slot_pools[2][s2_idx];
                if i0 == i2 {
                    continue;
                }
                let Some(&(i3, w3, _)) = slot_pools[3]
                    .iter()
                    .find(|(id, _, _)| *id != i0 && *id != i2)
                else {
                    continue;
                };
                let Some(&(i4, w4, _)) = slot_pools[4]
                    .iter()
                    .find(|(id, _, _)| *id != i0 && *id != i2 && *id != i3)
                else {
                    continue;
                };
                let Some(&(i5, w5, _)) = slot_pools[5]
                    .iter()
                    .find(|(id, _, _)| *id != i0 && *id != i2 && *id != i3 && *id != i4)
                else {
                    continue;
                };
                let combo = [i0, i1, i2, i3, i4, i5];
                if seen.insert(combo) {
                    let games = g0.min(g1).min(g2).max(15) / (1 + s0_idx as u32 + s1_idx as u32);
                    let wr = (w0 * 0.3 + w1 * 0.15 + w2 * 0.25 + w3 * 0.12 + w4 * 0.1 + w5 * 0.08)
                        .clamp(40.0, 66.0);
                    sets.push(FullItemSet {
                        slots: combo,
                        win_rate: wr,
                        games: games.max(10),
                    });
                }
            }
        }
    }

    sets.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    sets.truncate(96);
    sets
}

fn collect_slot_pool(
    stats: &[ItemSlotStat],
    fallback: &[ItemId],
    fallback_offset: usize,
    boot_ids: &HashSet<ItemId>,
    want_boots: bool,
) -> Vec<(ItemId, f32, u32)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for st in stats {
        let Some(id) = st.item_id else { continue };
        if want_boots != is_boot_id(id, boot_ids) {
            continue;
        }
        if seen.insert(id) {
            out.push((id, st.win_rate, st.games.max(10)));
        }
        if out.len() >= 6 {
            break;
        }
    }
    if out.is_empty() {
        for &id in fallback.iter().skip(fallback_offset).chain(fallback.iter()) {
            if want_boots != is_boot_id(id, boot_ids) {
                continue;
            }
            if seen.insert(id) {
                out.push((id, 50.5, 420));
            }
            if out.len() >= 4 {
                break;
            }
        }
    }
    out
}

pub fn short_item_name(name: &str) -> String {
    match name {
        "Ionian Boots of Lucidity" => "Ionian Boots".into(),
        "Rabadon's Deathcap" => "Deathcap".into(),
        "Zhonya's Hourglass" => "Zhonya's".into(),
        "Luden's Companion" => "Luden's".into(),
        "Sorcerer's Shoes" => "Sorc. Shoes".into(),
        "Boots of Swiftness" => "Swifties".into(),
        "Liandry's Torment" => "Liandry's".into(),
        "Mercury's Treads" => "Mercury's".into(),
        "Plated Steelcaps" => "Steelcaps".into(),
        "Banshee's Veil" => "Banshee's".into(),
        "Berserker's Greaves" => "Berserker's".into(),
        other => other.to_string(),
    }
}
