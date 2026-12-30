//! Pure, testable Stage 2 view & navigation models for Champion, Draft, Augments,
//! Settings, Command Palette, and global history navigation.

use std::collections::HashSet;

use diff_types::{
    AugmentId, AugmentRarity, AugmentRecommendation, AugmentVerdict, ChampionBuild, ChampionId,
    DamageProfile, DraftSessionPhase, DraftSlot, DraftState, FeedbackCategory, GameMode, ItemId,
    ItemSetStat, ItemStack, LiveGameState, MatchupEntry, Role, RuneId, RuneInfo, SkillKey, Tier,
    TierListEntry,
};

use crate::data::{CatalogIndex, ROLES_FIVE, normalize_query};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    TierList,
    Champion,
    Draft,
    Augments,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavHistoryEntry {
    pub tab: AppTab,
    pub champion_id: ChampionId,
    pub role: Option<Role>,
}

/// Browser-like workspace navigation history (`Alt+Left` / `Alt+Right`, `Alt+1..4`).
#[derive(Debug, Clone)]
pub struct NavHistory {
    entries: Vec<NavHistoryEntry>,
    pos: usize,
}

impl Default for NavHistory {
    fn default() -> Self {
        Self {
            entries: vec![NavHistoryEntry {
                tab: AppTab::TierList,
                champion_id: ChampionId(103),
                role: Some(Role::Mid),
            }],
            pos: 0,
        }
    }
}

impl NavHistory {
    pub fn current(&self) -> NavHistoryEntry {
        self.entries[self.pos]
    }

    pub fn navigate(
        &mut self,
        tab: AppTab,
        champion_id: Option<ChampionId>,
        role: Option<Option<Role>>,
    ) {
        let cur = self.current();
        let next = NavHistoryEntry {
            tab,
            champion_id: champion_id.unwrap_or(cur.champion_id),
            role: role.unwrap_or(cur.role),
        };
        if next == cur {
            return;
        }
        self.entries.truncate(self.pos + 1);
        self.entries.push(next);
        self.pos = self.entries.len() - 1;
    }

    pub fn back(&mut self) -> bool {
        if self.pos > 0 {
            self.pos -= 1;
            true
        } else {
            false
        }
    }

    pub fn forward(&mut self) -> bool {
        if self.pos + 1 < self.entries.len() {
            self.pos += 1;
            true
        } else {
            false
        }
    }
}

// ── 2.1 CHAMPION VIEW MODEL ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChampionTab {
    Overview,
    Items,
    Matchups,
    Augments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchupSort {
    Strong,
    Weak,
    Games,
}

pub const SHARD_ROWS: [[(RuneId, &str, &str); 3]; 3] = [
    [
        (RuneId(5008), "+9 Adaptive Force", "AF"),
        (RuneId(5005), "+10% Attack Speed", "AS"),
        (RuneId(5007), "+8 Ability Haste", "AH"),
    ],
    [
        (RuneId(5008), "+9 Adaptive Force", "AF"),
        (RuneId(5010), "+2% Move Speed", "MS"),
        (RuneId(5001), "+10-180 Health Scaling", "HP+"),
    ],
    [
        (RuneId(5011), "+65 Flat Health", "HP"),
        (RuneId(5013), "+10% Tenacity & Slow Resist", "TEN"),
        (RuneId(5001), "+10-180 Health Scaling", "HP+"),
    ],
];

pub fn compute_skill_priority(order: &[SkillKey]) -> [SkillKey; 3] {
    let mut counts = [0u8; 3];
    let mut finished_at = [99usize; 3];
    for (idx, &k) in order.iter().enumerate() {
        let slot = match k {
            SkillKey::Q => 0,
            SkillKey::W => 1,
            SkillKey::E => 2,
            SkillKey::R => continue,
        };
        counts[slot] += 1;
        if counts[slot] == 5 && finished_at[slot] == 99 {
            finished_at[slot] = idx;
        }
    }
    let mut keys = [(0usize, SkillKey::Q), (1, SkillKey::W), (2, SkillKey::E)];
    keys.sort_by(|&(ai, _), &(bi, _)| {
        finished_at[ai]
            .cmp(&finished_at[bi])
            .then_with(|| counts[bi].cmp(&counts[ai]))
    });
    [keys[0].1, keys[1].1, keys[2].1]
}

pub fn split_rune_style_rows(list: &[RuneInfo]) -> (Vec<RuneInfo>, Vec<Vec<RuneInfo>>) {
    let keystones: Vec<RuneInfo> = list.iter().filter(|r| r.is_keystone).cloned().collect();
    let minors: Vec<RuneInfo> = list.iter().filter(|r| !r.is_keystone).cloned().collect();
    let mut tiers = Vec::new();
    if !minors.is_empty() {
        let per_row = minors.len().div_ceil(3).max(3);
        for chunk in minors.chunks(per_row) {
            tiers.push(chunk.to_vec());
        }
    }
    tiers.truncate(3);
    (keystones, tiers)
}

pub fn build_item_sets_for_size(build: &ChampionBuild, set_size: usize) -> Vec<ItemSetStat> {
    let mut exact: Vec<ItemSetStat> = build
        .analytics
        .core_sets
        .iter()
        .filter(|s| s.items.len() == set_size)
        .cloned()
        .collect();
    exact.sort_by_key(|s| std::cmp::Reverse(s.games));
    if !exact.is_empty() {
        exact.truncate(8);
        return exact;
    }

    if set_size >= 4 {
        let mut base3: Vec<ItemSetStat> = build
            .analytics
            .core_sets
            .iter()
            .filter(|s| s.items.len() == 3)
            .cloned()
            .collect();
        base3.sort_by_key(|s| std::cmp::Reverse(s.games));
        base3.truncate(4);

        let extra4: Vec<_> = build
            .analytics
            .item_4
            .iter()
            .filter(|x| x.item_id.is_some())
            .take(3)
            .collect();
        let extra5: Vec<_> = build
            .analytics
            .item_5
            .iter()
            .filter(|x| x.item_id.is_some())
            .take(2)
            .collect();

        let mut synth = Vec::new();
        for b in &base3 {
            let existing: HashSet<ItemId> = b.items.iter().map(|i| i.item_id).collect();
            for e4 in &extra4 {
                let Some(id4) = e4.item_id else { continue };
                if existing.contains(&id4) {
                    continue;
                }
                if set_size == 4 {
                    let mut items = b.items.clone();
                    items.push(ItemStack {
                        item_id: id4,
                        count: 1,
                    });
                    synth.push(ItemSetStat {
                        items,
                        win_rate: (b.win_rate + e4.win_rate) * 0.5,
                        pick_rate: ((b.pick_rate * e4.pick_rate) / 100.0).max(0.4),
                        games: b.games.min(e4.games),
                        with_boots: b.with_boots,
                    });
                } else {
                    for e5 in &extra5 {
                        let Some(id5) = e5.item_id else { continue };
                        if existing.contains(&id5) || id5 == id4 {
                            continue;
                        }
                        let mut items = b.items.clone();
                        items.push(ItemStack {
                            item_id: id4,
                            count: 1,
                        });
                        items.push(ItemStack {
                            item_id: id5,
                            count: 1,
                        });
                        synth.push(ItemSetStat {
                            items,
                            win_rate: (b.win_rate + e5.win_rate) * 0.5,
                            pick_rate: ((b.pick_rate * e5.pick_rate) / 140.0).max(0.3),
                            games: b.games.min(e4.games).min(e5.games),
                            with_boots: b.with_boots,
                        });
                    }
                }
            }
        }
        synth.sort_by_key(|s| std::cmp::Reverse(s.games));
        synth.truncate(8);
        return synth;
    }

    let mut fallback = build.analytics.core_sets.clone();
    fallback.truncate(8);
    fallback
}

pub fn filter_and_sort_matchups(
    matchups: &[MatchupEntry],
    catalog: &CatalogIndex,
    search: &str,
    sort: MatchupSort,
) -> Vec<MatchupEntry> {
    let needle = normalize_query(search.trim());
    let mut list: Vec<MatchupEntry> = matchups
        .iter()
        .filter(|m| {
            if needle.is_empty() {
                return true;
            }
            normalize_query(&catalog.champion_name(m.opponent_id)).contains(&needle)
        })
        .cloned()
        .collect();
    list.sort_by(|a, b| match sort {
        MatchupSort::Strong => b.delta.total_cmp(&a.delta),
        MatchupSort::Weak => a.delta.total_cmp(&b.delta),
        MatchupSort::Games => b.matches.cmp(&a.matches),
    });
    list
}

// ── 2.2 DRAFT VIEW MODEL ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftPhaseTab {
    Ban,
    Pick,
    Build,
    InGame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftSetupTab {
    Overview,
    Items,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftDockSection {
    Top,
    Sheet,
    Matrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftSheetSort {
    Pick,
    Win,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftExplorerMode {
    Slots,
    Sets,
    Early,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftRuneTab {
    Recommended,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftPickerTarget {
    AllySlot(usize),
    EnemySlot(usize),
    AllyBan(usize),
    EnemyBan(usize),
}

#[derive(Debug, Clone)]
pub struct DraftCandidate {
    pub champion_id: ChampionId,
    pub tier: Tier,
    pub win_rate: f32,
    pub ban_rate: f32,
    pub delta: f32,
    pub in_pool: bool,
    pub reason: String,
}

pub fn create_empty_draft(mode: GameMode) -> DraftState {
    DraftState {
        mode,
        allies: ROLES_FIVE
            .iter()
            .enumerate()
            .map(|(i, &r)| DraftSlot {
                cell_id: i as u32,
                champion_id: None,
                assigned_role: Some(r),
                is_local_player: r == Role::Mid,
                completed: false,
                is_acting: false,
                is_hovering: false,
            })
            .collect(),
        enemies: ROLES_FIVE
            .iter()
            .enumerate()
            .map(|(i, &r)| DraftSlot {
                cell_id: (i + 5) as u32,
                champion_id: None,
                assigned_role: Some(r),
                is_local_player: false,
                completed: false,
                is_acting: false,
                is_hovering: false,
            })
            .collect(),
        ally_bans: Vec::new(),
        enemy_bans: Vec::new(),
        bench_champions: Vec::new(),
        local_champion: None,
        win_probability: Some(50.0),
        ally_damage: Some(DamageProfile {
            physical_pct: 50.0,
            magic_pct: 45.0,
            true_pct: 5.0,
        }),
        recommendations: Vec::new(),
        session_phase: DraftSessionPhase::Unknown,
        local_action_id: None,
        local_action_type: None,
        local_action_in_progress: false,
        phase_time_left_ms: None,
    }
}

fn find_champ_by_keys(catalog: &CatalogIndex, keys: &[&str]) -> Option<ChampionId> {
    for &key in keys {
        if let Some(c) = catalog
            .champion_list
            .iter()
            .find(|c| c.key.eq_ignore_ascii_case(key) || c.name.eq_ignore_ascii_case(key))
        {
            return Some(c.id);
        }
    }
    None
}

pub fn create_sample_draft(catalog: &CatalogIndex) -> DraftState {
    let ally_top = find_champ_by_keys(catalog, &["Ornn", "Aatrox", "Darius"]);
    let ally_jgl = find_champ_by_keys(catalog, &["Vi", "Viego", "LeeSin"]);
    let ally_adc = find_champ_by_keys(catalog, &["Jinx", "Caitlyn", "Ezreal"]);

    let enemy_top = find_champ_by_keys(catalog, &["Renekton", "Darius", "Aatrox"]);
    let enemy_jgl = find_champ_by_keys(catalog, &["LeeSin", "Viego", "Vi"]);
    let enemy_mid = find_champ_by_keys(catalog, &["Syndra", "Sylas", "Orianna"]);
    let enemy_adc = find_champ_by_keys(catalog, &["Kaisa", "Ezreal", "Caitlyn"]);
    let enemy_sup = find_champ_by_keys(catalog, &["Nautilus", "Thresh", "Lux"]);

    let ally_bans: Vec<ChampionId> = [
        find_champ_by_keys(catalog, &["Yone", "Yasuo"]),
        find_champ_by_keys(catalog, &["Shaco", "Zed"]),
        find_champ_by_keys(catalog, &["Lulu", "Lux"]),
        find_champ_by_keys(catalog, &["Draven", "Caitlyn"]),
    ]
    .into_iter()
    .flatten()
    .collect();

    let enemy_bans: Vec<ChampionId> = [
        find_champ_by_keys(catalog, &["Ambessa", "Darius"]),
        find_champ_by_keys(catalog, &["Diana", "Katarina"]),
        find_champ_by_keys(catalog, &["Mel", "Orianna"]),
        find_champ_by_keys(catalog, &["Blitzcrank", "Thresh"]),
        find_champ_by_keys(catalog, &["Zed", "Yasuo"]),
    ]
    .into_iter()
    .flatten()
    .collect();

    DraftState {
        mode: GameMode::RankedSolo,
        allies: vec![
            DraftSlot {
                cell_id: 0,
                champion_id: ally_top,
                assigned_role: Some(Role::Top),
                is_local_player: false,
                completed: ally_top.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 1,
                champion_id: ally_jgl,
                assigned_role: Some(Role::Jungle),
                is_local_player: false,
                completed: ally_jgl.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 2,
                champion_id: None,
                assigned_role: Some(Role::Mid),
                is_local_player: true,
                completed: false,
                is_acting: true,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 3,
                champion_id: ally_adc,
                assigned_role: Some(Role::Adc),
                is_local_player: false,
                completed: ally_adc.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 4,
                champion_id: None,
                assigned_role: Some(Role::Support),
                is_local_player: false,
                completed: false,
                is_acting: false,
                is_hovering: false,
            },
        ],
        enemies: vec![
            DraftSlot {
                cell_id: 5,
                champion_id: enemy_top,
                assigned_role: Some(Role::Top),
                is_local_player: false,
                completed: enemy_top.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 6,
                champion_id: enemy_jgl,
                assigned_role: Some(Role::Jungle),
                is_local_player: false,
                completed: enemy_jgl.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 7,
                champion_id: enemy_mid,
                assigned_role: Some(Role::Mid),
                is_local_player: false,
                completed: enemy_mid.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 8,
                champion_id: enemy_adc,
                assigned_role: Some(Role::Adc),
                is_local_player: false,
                completed: enemy_adc.is_some(),
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 9,
                champion_id: enemy_sup,
                assigned_role: Some(Role::Support),
                is_local_player: false,
                completed: enemy_sup.is_some(),
                is_acting: false,
                is_hovering: false,
            },
        ],
        ally_bans,
        enemy_bans,
        bench_champions: Vec::new(),
        local_champion: None,
        win_probability: Some(50.4),
        ally_damage: Some(DamageProfile {
            physical_pct: 68.0,
            magic_pct: 26.0,
            true_pct: 6.0,
        }),
        recommendations: Vec::new(),
        session_phase: DraftSessionPhase::Picking,
        local_action_id: None,
        local_action_type: None,
        local_action_in_progress: false,
        phase_time_left_ms: None,
    }
}

pub fn role_column_index(role: Role) -> usize {
    match role {
        Role::Top => 0,
        Role::Jungle => 1,
        Role::Mid => 2,
        Role::Adc => 3,
        Role::Support => 4,
    }
}

/// Aligns raw LCU team slots (which arrive in pick order and often omit enemy assigned roles)
/// into the 5 display columns `[Top, Jungle, Mid, Adc, Support]` for role-based queues,
/// or sequential order `[0..5]` for non-role queues (ARAM, ARAM Mayhem, Arena).
pub fn map_team_to_five_roles<'a>(
    slots: &'a [DraftSlot],
    catalog: &CatalogIndex,
    is_role_mode: bool,
) -> [Option<&'a DraftSlot>; 5] {
    let mut out: [Option<&'a DraftSlot>; 5] = [None; 5];
    if !is_role_mode {
        for (i, slot) in slots.iter().take(5).enumerate() {
            out[i] = Some(slot);
        }
        return out;
    }

    let mut placed = vec![false; slots.len()];

    // Pass 1: exact assigned roles
    for (idx, slot) in slots.iter().enumerate() {
        if let Some(role) = slot.assigned_role {
            let col = role_column_index(role);
            if out[col].is_none() {
                out[col] = Some(slot);
                placed[idx] = true;
            }
        }
    }

    // Pass 2: infer role from champion when assigned_role is hidden (e.g. enemy team in Ranked LCU)
    for (idx, slot) in slots.iter().enumerate() {
        if placed[idx] {
            continue;
        }
        if let Some(cid) = slot.champion_id
            && let Some(champ) = catalog.champions.get(&cid)
        {
            let inferred = diff_core::infer_primary_role(champ);
            let col = role_column_index(inferred);
            if out[col].is_none() {
                out[col] = Some(slot);
                placed[idx] = true;
            }
        }
    }

    // Pass 3: fill any remaining open slots in order so no player is ever hidden
    for (idx, slot) in slots.iter().enumerate() {
        if placed[idx] {
            continue;
        }
        if let Some(empty) = out.iter_mut().find(|entry| entry.is_none()) {
            *empty = Some(slot);
        }
    }

    out
}

/// Determines which Draft phase tab should be shown automatically for a live LCU session.
pub fn auto_phase_tab_for_session(draft: &DraftState) -> Option<DraftPhaseTab> {
    let local_locked = draft
        .allies
        .iter()
        .find(|s| s.is_local_player)
        .is_some_and(|s| s.completed && s.champion_id.is_some());

    if matches!(draft.mode, GameMode::Aram | GameMode::AramMayhem) && local_locked {
        return Some(DraftPhaseTab::Build);
    }

    match draft.session_phase {
        DraftSessionPhase::Planning | DraftSessionPhase::Banning => Some(DraftPhaseTab::Ban),
        DraftSessionPhase::Picking => {
            if local_locked {
                Some(DraftPhaseTab::Build)
            } else {
                Some(DraftPhaseTab::Pick)
            }
        }
        DraftSessionPhase::Finalization => Some(DraftPhaseTab::Build),
        DraftSessionPhase::Unknown => {
            if local_locked {
                Some(DraftPhaseTab::Build)
            } else {
                None
            }
        }
    }
}

/// Synthesizes (or carries forward) a `DraftState` when the match is actively `InGame`,
/// so the 5v5 lineup bar, enemy lane matchup, and damage profile work even if `diff` was
/// opened mid-match.
pub fn draft_from_live_game(live: &LiveGameState, prev_draft: Option<&DraftState>) -> DraftState {
    if live.players.is_empty() {
        if let Some(prev) = prev_draft {
            let mut carried = prev.clone();
            carried.mode = live.mode;
            if live.champion_id.0 > 0 {
                carried.local_champion = Some(live.champion_id);
            }
            carried.session_phase = DraftSessionPhase::Finalization;
            carried.local_action_id = None;
            carried.local_action_type = None;
            carried.local_action_in_progress = false;
            carried.phase_time_left_ms = None;
            return carried;
        }
        let mut fallback = create_empty_draft(live.mode);
        if live.champion_id.0 > 0 {
            fallback.local_champion = Some(live.champion_id);
            let target_role = live.local_role.unwrap_or(Role::Mid);
            if let Some(slot) = fallback
                .allies
                .iter_mut()
                .find(|s| s.assigned_role == Some(target_role))
            {
                slot.champion_id = Some(live.champion_id);
                slot.is_local_player = true;
                slot.completed = true;
            }
        }
        fallback.session_phase = DraftSessionPhase::Finalization;
        return fallback;
    }

    let mut allies = Vec::new();
    let mut enemies = Vec::new();
    for (idx, p) in live.players.iter().enumerate() {
        let slot = DraftSlot {
            cell_id: idx as u32,
            champion_id: (p.champion_id.0 > 0).then_some(p.champion_id),
            assigned_role: p.assigned_role,
            is_local_player: p.is_local_player,
            completed: p.champion_id.0 > 0,
            is_acting: false,
            is_hovering: false,
        };
        if p.is_ally {
            allies.push(slot);
        } else {
            enemies.push(slot);
        }
    }

    let mode = match prev_draft {
        Some(prev) if live.mode == GameMode::RankedSolo && prev.mode == GameMode::Normal => {
            GameMode::Normal
        }
        _ => live.mode,
    };

    DraftState {
        mode,
        allies,
        enemies,
        ally_bans: prev_draft.map(|d| d.ally_bans.clone()).unwrap_or_default(),
        enemy_bans: prev_draft.map(|d| d.enemy_bans.clone()).unwrap_or_default(),
        bench_champions: Vec::new(),
        local_champion: (live.champion_id.0 > 0).then_some(live.champion_id),
        win_probability: prev_draft.and_then(|d| d.win_probability),
        ally_damage: prev_draft.and_then(|d| d.ally_damage.clone()),
        recommendations: prev_draft
            .map(|d| d.recommendations.clone())
            .unwrap_or_default(),
        session_phase: DraftSessionPhase::Finalization,
        local_action_id: None,
        local_action_type: None,
        local_action_in_progress: false,
        phase_time_left_ms: None,
    }
}

pub fn build_draft_candidates(
    draft: &DraftState,
    tier_entries: &[TierListEntry],
    pinned: &[ChampionId],
    catalog: &CatalogIndex,
    search: &str,
    for_ban: bool,
) -> Vec<DraftCandidate> {
    let mut unavailable = HashSet::new();
    for s in draft.allies.iter().chain(draft.enemies.iter()) {
        if let Some(id) = s.champion_id {
            unavailable.insert(id);
        }
    }
    for &id in draft.ally_bans.iter().chain(draft.enemy_bans.iter()) {
        unavailable.insert(id);
    }

    let pinned_set: HashSet<ChampionId> = pinned.iter().copied().collect();
    let needle = normalize_query(search.trim());
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if !for_ban {
        for rec in &draft.recommendations {
            if unavailable.contains(&rec.champion_id) || !seen.insert(rec.champion_id) {
                continue;
            }
            if !needle.is_empty()
                && !normalize_query(&catalog.champion_name(rec.champion_id)).contains(&needle)
            {
                continue;
            }
            let tier_entry = tier_entries
                .iter()
                .find(|e| e.champion_id == rec.champion_id);
            let tier = tier_entry.map(|e| e.tier).unwrap_or(Tier::A);
            out.push(DraftCandidate {
                champion_id: rec.champion_id,
                tier,
                win_rate: rec.predicted_win_rate,
                ban_rate: tier_entry.map(|e| e.ban_rate).unwrap_or(0.0),
                delta: rec.predicted_win_rate - draft.win_probability.unwrap_or(50.0),
                in_pool: rec.in_champion_pool || pinned_set.contains(&rec.champion_id),
                reason: rec
                    .reasons
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Strong draft fit".into()),
            });
        }
    }

    let mut sorted_tier = tier_entries.to_vec();
    if for_ban {
        sorted_tier.sort_by(|a, b| {
            let sa = a.win_rate + a.ban_rate * 0.25;
            let sb = b.win_rate + b.ban_rate * 0.25;
            sb.total_cmp(&sa)
        });
    } else {
        sorted_tier.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
    }

    for entry in sorted_tier {
        if unavailable.contains(&entry.champion_id) || !seen.insert(entry.champion_id) {
            continue;
        }
        if !needle.is_empty()
            && !normalize_query(&catalog.champion_name(entry.champion_id)).contains(&needle)
        {
            continue;
        }
        let reason = if for_ban {
            format!(
                "High threat ({:.1}% WR · {:.1}% ban)",
                entry.win_rate, entry.ban_rate
            )
        } else {
            format!(
                "Meta pick ({:.1}% WR · {:.1}% pick)",
                entry.win_rate, entry.pick_rate
            )
        };
        out.push(DraftCandidate {
            champion_id: entry.champion_id,
            tier: entry.tier,
            win_rate: entry.win_rate,
            ban_rate: entry.ban_rate,
            delta: if for_ban {
                -(entry.win_rate - 50.0)
            } else {
                entry.win_rate - 50.0
            },
            in_pool: pinned_set.contains(&entry.champion_id),
            reason,
        });
        if out.len() >= 24 {
            break;
        }
    }

    out
}

// ── 2.3 AUGMENTS VIEW MODEL ──

#[derive(Debug, Clone, Default)]
pub struct AugmentsModel {
    pub rarity: Option<AugmentRarity>,
    pub search: String,
    pub champion_filter: Option<ChampionId>,
    pub detected_options: Vec<AugmentId>,
    pub recs: Vec<AugmentRecommendation>,
    pub loading: bool,
}

impl AugmentsModel {
    pub fn clear_detected_on_disconnect(&mut self) {
        self.detected_options.clear();
    }

    pub fn detected_cards(&self) -> Vec<(AugmentRecommendation, bool)> {
        if self.detected_options.is_empty() || self.recs.is_empty() {
            return Vec::new();
        }
        let mut cards: Vec<AugmentRecommendation> = self
            .detected_options
            .iter()
            .filter_map(|id| self.recs.iter().find(|r| r.augment_id == *id).cloned())
            .take(3)
            .collect();
        // When MockLeagueAdapter emits synthetic IDs (e.g. 9001/9003/9004) against the real
        // 64M ARAM Mayhem dataset, map them deterministically to 3 distinct recommendations
        // so the detected-roll spotlight always renders realistic options.
        if cards.is_empty() {
            let n = self.recs.len();
            let picks = [0, n / 3, (n * 2) / 3];
            let mut seen = HashSet::new();
            for idx in picks {
                if let Some(rec) = self.recs.get(idx)
                    && seen.insert(rec.augment_id)
                {
                    cards.push(rec.clone());
                }
            }
        }
        let best_score = cards
            .iter()
            .map(|c| c.score)
            .fold(f32::NEG_INFINITY, f32::max);
        cards
            .into_iter()
            .map(|c| {
                let is_best = best_score >= 60.0
                    && (c.score - best_score).abs() < 0.05
                    && c.verdict != Some(AugmentVerdict::Reroll);
                (c, is_best)
            })
            .collect()
    }

    pub fn filtered_recs(&self, catalog: &CatalogIndex) -> Vec<AugmentRecommendation> {
        let q = self.search.trim().to_lowercase();
        let mut out: Vec<AugmentRecommendation> = self
            .recs
            .iter()
            .filter(|rec| {
                if let Some(r) = self.rarity
                    && rec.rarity != r
                {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                let info = catalog.augments.get(&rec.augment_id);
                let name = info.map(|i| i.name.as_str()).unwrap_or("");
                let desc = info.map(|i| i.description.as_str()).unwrap_or("");
                let note = rec.synergy_note.as_deref().unwrap_or("");
                let tags = info.map(|i| i.tags.join(" ")).unwrap_or_default();
                format!("{name} {desc} {note} {tags}")
                    .to_lowercase()
                    .contains(&q)
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
        out
    }
}

// ── 2.5 COMMAND PALETTE & DIALOG MODELS ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteMode {
    Find,
    Pin,
    DraftPick(DraftPickerTarget),
    AugmentChampionFilter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteItem {
    Page(AppTab, &'static str),
    Champion(ChampionId),
}

pub fn build_palette_items(
    catalog: &CatalogIndex,
    mode: PaletteMode,
    pinned: &[ChampionId],
    query: &str,
) -> Vec<PaletteItem> {
    let q = query.trim().to_lowercase();
    let norm = normalize_query(&q);
    let pinned_set: HashSet<ChampionId> = pinned.iter().copied().collect();
    let mut items = Vec::new();

    if mode == PaletteMode::Find && !norm.is_empty() {
        for (tab, label) in [
            (AppTab::TierList, "Tier List"),
            (AppTab::Champion, "Builds"),
            (AppTab::Draft, "Draft"),
            (AppTab::Augments, "Augments"),
            (AppTab::Settings, "Settings"),
        ] {
            if normalize_query(label).contains(&norm) {
                items.push(PaletteItem::Page(tab, label));
            }
        }
    }

    let mut champs: Vec<_> = catalog
        .champion_list
        .iter()
        .filter(|c| {
            if q.is_empty() {
                return true;
            }
            c.name.to_lowercase().contains(&q)
                || normalize_query(&c.name).contains(&norm)
                || c.title.to_lowercase().contains(&q)
                || c.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .collect();

    champs.sort_by(|a, b| {
        if !norm.is_empty() {
            let a_starts = normalize_query(&a.name).starts_with(&norm);
            let b_starts = normalize_query(&b.name).starts_with(&norm);
            b_starts.cmp(&a_starts).then_with(|| a.name.cmp(&b.name))
        } else {
            let a_pin = pinned_set.contains(&a.id);
            let b_pin = pinned_set.contains(&b.id);
            b_pin.cmp(&a_pin).then_with(|| a.name.cmp(&b.name))
        }
    });

    for c in champs.into_iter().take(32) {
        items.push(PaletteItem::Champion(c.id));
    }

    items
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveDialog {
    Hud,
    Client,
    Shortcuts,
    Feedback,
}

#[derive(Debug, Clone)]
pub struct FeedbackDraft {
    pub category: FeedbackCategory,
    pub author: String,
    pub message: String,
    pub include_diagnostics: bool,
    pub submitting: bool,
    pub error: Option<String>,
    pub sent: bool,
}

impl Default for FeedbackDraft {
    fn default() -> Self {
        Self {
            category: FeedbackCategory::Bug,
            author: String::new(),
            message: String::new(),
            include_diagnostics: true,
            submitting: false,
            error: None,
            sent: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Overlay,
    Developer,
}

// ── 2.2 DRAFT VIEW / BUILD SHEET HELPERS ──

fn infer_fallback_tier(wr: f32) -> Tier {
    if wr >= 53.0 {
        Tier::SPlus
    } else if wr >= 51.6 {
        Tier::S
    } else if wr >= 50.4 {
        Tier::A
    } else if wr >= 49.4 {
        Tier::B
    } else if wr >= 48.5 {
        Tier::C
    } else {
        Tier::D
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DraftSort {
    Fit,
    Meta,
    Counter,
}

pub fn draft_view_candidates(
    view_draft: &DraftState,
    tier_entries: &[TierListEntry],
    pinned: &[ChampionId],
    catalog: &CatalogIndex,
    search: &str,
    for_ban: bool,
    active_role: Role,
) -> Vec<DraftCandidate> {
    use crate::data::{fmt_pct, normalize_query, role_label};
    let pinned_set: HashSet<ChampionId> = pinned.iter().copied().collect();
    let role_lbl = role_label(active_role);
    let q = normalize_query(search.trim());

    let mut out: Vec<DraftCandidate> = Vec::new();
    if !for_ban {
        let mut unavailable: HashSet<ChampionId> = HashSet::new();
        for s in &view_draft.allies {
            // Keep the active role's uncompleted hover selectable in candidate suggestions
            if (s.completed || s.assigned_role != Some(active_role))
                && let Some(id) = s.champion_id
            {
                unavailable.insert(id);
            }
        }
        for s in &view_draft.enemies {
            if let Some(id) = s.champion_id {
                unavailable.insert(id);
            }
        }
        unavailable.extend(view_draft.ally_bans.iter().copied());
        unavailable.extend(view_draft.enemy_bans.iter().copied());

        let tier_map: std::collections::HashMap<ChampionId, &TierListEntry> =
            tier_entries.iter().map(|e| (e.champion_id, e)).collect();
        let rec_by_id: std::collections::HashMap<ChampionId, &diff_types::DraftRecommendation> =
            view_draft
                .recommendations
                .iter()
                .map(|r| (r.champion_id, r))
                .collect();
        let mut seen: HashSet<ChampionId> = HashSet::new();

        for rec in &view_draft.recommendations {
            if unavailable.contains(&rec.champion_id) || seen.contains(&rec.champion_id) {
                continue;
            }
            if !tier_map.is_empty() && !tier_map.contains_key(&rec.champion_id) {
                continue;
            }
            let te = tier_map.get(&rec.champion_id).copied();
            let pred_wr = te.map(|t| t.win_rate).unwrap_or(rec.predicted_win_rate);
            let est_delta = rec.predicted_win_rate - view_draft.win_probability.unwrap_or(50.);
            seen.insert(rec.champion_id);
            out.push(DraftCandidate {
                champion_id: rec.champion_id,
                tier: te
                    .map(|t| t.tier)
                    .unwrap_or_else(|| infer_fallback_tier(pred_wr)),
                win_rate: pred_wr,
                ban_rate: te.map(|t| t.ban_rate).unwrap_or(0.0),
                delta: est_delta,
                in_pool: rec.in_champion_pool || pinned_set.contains(&rec.champion_id),
                reason: if !rec.reasons.is_empty() {
                    rec.reasons.join(" · ")
                } else {
                    format!(
                        "Strong {role_lbl} pick ({} WR).",
                        fmt_pct(te.map(|t| t.win_rate).unwrap_or(pred_wr))
                    )
                },
            });
        }

        {
            let mut sorted_tier: Vec<&TierListEntry> = tier_entries
                .iter()
                .filter(|e| !unavailable.contains(&e.champion_id) && !seen.contains(&e.champion_id))
                .collect();
            sorted_tier.sort_by(|a, b| {
                let pin_diff = (pinned_set.contains(&b.champion_id) as i32)
                    - (pinned_set.contains(&a.champion_id) as i32);
                if pin_diff != 0 {
                    return pin_diff.cmp(&0);
                }
                let sa = a.win_rate + (a.pick_rate * 0.12).min(3.0);
                let sb = b.win_rate + (b.pick_rate * 0.12).min(3.0);
                sb.total_cmp(&sa)
            });
            for te in sorted_tier {
                let rec = rec_by_id.get(&te.champion_id).copied();
                let wr = te.win_rate;
                let est_delta = 0.0;
                seen.insert(te.champion_id);
                out.push(DraftCandidate {
                    champion_id: te.champion_id,
                    tier: te.tier,
                    win_rate: wr,
                    ban_rate: te.ban_rate,
                    delta: est_delta,
                    in_pool: pinned_set.contains(&te.champion_id),
                    reason: if let Some(r) = rec.filter(|r| !r.reasons.is_empty()) {
                        r.reasons.join(" · ")
                    } else {
                        format!(
                            "High-impact {role_lbl} meta pick ({} WR · {} pick rate).",
                            fmt_pct(wr),
                            fmt_pct(te.pick_rate)
                        )
                    },
                });
            }
        }
        out.sort_by(|a, b| {
            b.delta
                .total_cmp(&a.delta)
                .then_with(|| b.in_pool.cmp(&a.in_pool))
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
    } else {
        let mut banned: HashSet<ChampionId> = HashSet::new();
        banned.extend(view_draft.ally_bans.iter().copied());
        banned.extend(view_draft.enemy_bans.iter().copied());
        let mut picked: HashSet<ChampionId> = HashSet::new();
        for s in view_draft.allies.iter().chain(view_draft.enemies.iter()) {
            if let Some(id) = s.champion_id {
                picked.insert(id);
            }
        }
        let mut sorted: Vec<&TierListEntry> = tier_entries
            .iter()
            .filter(|e| !banned.contains(&e.champion_id) && !picked.contains(&e.champion_id))
            .collect();
        sorted.sort_by(|a, b| {
            let sa = a.ban_rate * 0.7 + (a.win_rate - 48.0) * 2.2;
            let sb = b.ban_rate * 0.7 + (b.win_rate - 48.0) * 2.2;
            sb.total_cmp(&sa)
        });
        for e in sorted {
            let threat_wr = e.win_rate;
            let your_expected = ((100.0 - threat_wr) * 10.0).round() / 10.0;
            let cname = catalog
                .champions
                .get(&e.champion_id)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| format!("#{}", e.champion_id.0));
            out.push(DraftCandidate {
                champion_id: e.champion_id,
                tier: e.tier,
                win_rate: threat_wr,
                ban_rate: e.ban_rate,
                delta: your_expected,
                in_pool: false,
                reason: format!(
                    "{cname} holds {} WR and {} ban rate in {role_lbl}.",
                    fmt_pct(threat_wr),
                    fmt_pct(e.ban_rate)
                ),
            });
        }
    }

    if !q.is_empty() {
        out.retain(|c| {
            let Some(champ) = catalog.champions.get(&c.champion_id) else {
                return false;
            };
            normalize_query(&champ.name).contains(&q)
                || normalize_query(&champ.key).contains(&q)
                || crate::data::tier_label(c.tier).to_ascii_lowercase() == q
        });
    }
    out
}

#[derive(Debug, Clone)]
pub struct DraftRuneOption {
    pub id: String,
    pub label: String,
    pub setup: diff_types::RunePageSetup,
    pub win_rate: Option<f32>,
    pub games: u32,
    pub recommended: bool,
}

fn rune_fingerprint(setup: &diff_types::RunePageSetup) -> String {
    let p = &setup.selected_perk_ids;
    let primary: Vec<String> = p.iter().take(4).map(|r| r.0.to_string()).collect();
    let mut secondary: Vec<u32> = p.iter().skip(4).take(2).map(|r| r.0).collect();
    secondary.sort();
    format!(
        "{}:{}:{}:{}",
        setup.primary_style_id,
        setup.sub_style_id,
        primary.join(","),
        secondary
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    )
}

pub fn build_draft_rune_options(
    build: &ChampionBuild,
    catalog: &CatalogIndex,
) -> Vec<DraftRuneOption> {
    let mut out: Vec<DraftRuneOption> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let base_games = build.analytics.total_games.max(1);
    let base_wr = build.win_rate;

    let push_unique =
        |opt: DraftRuneOption, seen: &mut HashSet<String>, out: &mut Vec<DraftRuneOption>| {
            let fp = rune_fingerprint(&opt.setup);
            if seen.insert(fp) {
                out.push(opt);
            }
        };

    push_unique(
        DraftRuneOption {
            id: "primary".into(),
            label: "Meta Core".into(),
            setup: build.runes.clone(),
            win_rate: Some(base_wr),
            games: ((base_games as f32 * 0.52).round() as u32).max(1),
            recommended: true,
        },
        &mut seen,
        &mut out,
    );

    let cdragon = catalog
        .recommended_runes_by_champion
        .get(&build.champion_id)
        .cloned()
        .unwrap_or_default();
    let is_aram = matches!(build.mode, GameMode::Aram | GameMode::AramMayhem);
    let target_map = if is_aram { 12 } else { 11 };
    let filtered: Vec<_> = cdragon
        .iter()
        .filter(|r| r.map_id == target_map)
        .cloned()
        .collect();
    let list = if filtered.is_empty() {
        cdragon
    } else {
        filtered
    };
    let champ_name = catalog
        .champions
        .get(&build.champion_id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Champion".into());
    for (idx, rec) in list.into_iter().enumerate() {
        if rec.perk_ids.len() < 6 {
            continue;
        }
        let setup = diff_types::RunePageSetup {
            name: format!(
                "{} · {} #{}",
                champ_name,
                if rec.position.is_empty() {
                    "Preset"
                } else {
                    rec.position.as_str()
                },
                idx + 1
            ),
            primary_style_id: rec.primary_style_id,
            sub_style_id: rec.sub_style_id,
            selected_perk_ids: rec.perk_ids.clone(),
        };
        let share = (0.28 - idx as f32 * 0.06).max(0.08);
        let wr_delta = if idx == 0 {
            0.4
        } else if idx == 1 {
            -0.5
        } else {
            0.2
        };
        push_unique(
            DraftRuneOption {
                id: format!("cdragon-{idx}"),
                label: if rec.position.is_empty() {
                    format!("Preset {}", idx + 1)
                } else {
                    format!("{} Preset", rec.position)
                },
                setup,
                win_rate: Some(((base_wr + wr_delta) * 10.0).round() / 10.0),
                games: ((base_games as f32 * share).round() as u32).max(1),
                recommended: idx < 2,
            },
            &mut seen,
            &mut out,
        );
    }
    out
}

pub fn ensure_core_sets(build: &ChampionBuild) -> Vec<ItemSetStat> {
    if !build.analytics.core_sets.is_empty() {
        return build.analytics.core_sets.clone();
    }
    let core = &build.items.core;
    let boot = build.items.boots.first().copied();
    let mut fallback = Vec::new();
    if core.len() >= 2 {
        fallback.push(ItemSetStat {
            items: core
                .iter()
                .take(3)
                .map(|id| ItemStack {
                    item_id: *id,
                    count: 1,
                })
                .collect(),
            win_rate: build.win_rate,
            pick_rate: 48.0,
            games: build.analytics.total_games.max(1),
            with_boots: false,
        });
    }
    if core.len() >= 2
        && let Some(boot) = boot
    {
        fallback.push(ItemSetStat {
            items: vec![
                ItemStack {
                    item_id: core[0],
                    count: 1,
                },
                ItemStack {
                    item_id: boot,
                    count: 1,
                },
                ItemStack {
                    item_id: core[1],
                    count: 1,
                },
            ],
            win_rate: build.win_rate,
            pick_rate: 36.0,
            games: ((build.analytics.total_games as f32 * 0.7).round() as u32).max(1),
            with_boots: true,
        });
    }
    fallback
}

pub const DRAFT_SLOT_KEYS: [&str; 6] = ["item1", "boots", "item2", "item3", "item4", "item5"];
pub const DRAFT_SLOT_LABELS: [&str; 6] = [
    "First item",
    "Boots",
    "Second item",
    "Third item",
    "Fourth item",
    "Fifth item",
];

pub fn map_set_to_slots(items: &[ItemId], boot_candidates: &[ItemId]) -> [Option<ItemId>; 6] {
    let mut boots: HashSet<ItemId> = [
        1001u32, 2422, 3006, 3009, 3020, 3047, 3111, 3117, 3158, 3170, 3171, 3172, 3173, 3174,
        3175, 3176,
    ]
    .into_iter()
    .map(ItemId)
    .collect();
    boots.extend(boot_candidates.iter().copied());
    let mut mapped = [None; 6];
    let mut next_slot = 2usize; // index 0 = item1, 1 = boots
    for &id in items {
        if boots.contains(&id) && mapped[1].is_none() {
            mapped[1] = Some(id);
        } else if next_slot <= 5 {
            mapped[next_slot] = Some(id);
            next_slot += 1;
        }
    }
    mapped
}

pub fn draft_slot_items(build: &ChampionBuild, slot_idx: usize) -> Vec<diff_types::ItemSlotStat> {
    let raw = match slot_idx {
        0 => &build.analytics.item_1,
        1 => &build.analytics.boots,
        2 => &build.analytics.item_2,
        3 => &build.analytics.item_3,
        4 => &build.analytics.item_4,
        _ => &build.analytics.item_5,
    };
    raw.iter()
        .filter(|e| e.item_id.is_some())
        .cloned()
        .collect()
}

pub fn strip_html_opt(raw: Option<&str>) -> Option<String> {
    raw.map(crate::data::strip_html).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod draft_v4_tests {
    use super::*;
    use diff_types::{ChampionSummary, DraftRecommendation, TierListEntry};

    fn test_catalog() -> CatalogIndex {
        let mut catalog = CatalogIndex::default();
        for (id, key, name) in [
            (103, "Ahri", "Ahri"),
            (711, "Vex", "Vex"),
            (157, "Yasuo", "Yasuo"),
            (105, "Fizz", "Fizz"),
            (134, "Syndra", "Syndra"),
        ] {
            let summary = ChampionSummary {
                id: ChampionId(id),
                key: key.into(),
                name: name.into(),
                title: String::new(),
                icon_url: String::new(),
                tags: Vec::new(),
            };
            catalog.champions.insert(ChampionId(id), summary.clone());
            catalog.champion_list.push(summary);
        }
        catalog
    }

    fn tier_entry(id: u32, tier: Tier, wr: f32, pr: f32, br: f32) -> TierListEntry {
        TierListEntry {
            champion_id: ChampionId(id),
            role: Some(Role::Mid),
            tier,
            win_rate: wr,
            pick_rate: pr,
            ban_rate: br,
            matches: 5000,
            counters: Vec::new(),
            trend: 0,
        }
    }

    #[test]
    fn search_includes_candidates_outside_first_twelve() {
        let catalog = test_catalog();
        let draft = create_empty_draft(GameMode::RankedSolo);
        let mut entries: Vec<_> = (200..216)
            .map(|id| tier_entry(id, Tier::S, 54., 10., 20.))
            .collect();
        entries.push(tier_entry(103, Tier::A, 48., 2., 1.));
        for ban in [false, true] {
            let found =
                draft_view_candidates(&draft, &entries, &[], &catalog, "Ahri", ban, Role::Mid);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].champion_id, ChampionId(103));
        }
    }

    #[test]
    fn draft_view_candidates_bans_carry_ban_rate_and_exclude_unavailable() {
        let catalog = test_catalog();
        let mut draft = create_empty_draft(GameMode::RankedSolo);
        draft.ally_bans.push(ChampionId(105)); // Fizz already banned
        draft.enemies[2].champion_id = Some(ChampionId(134)); // Syndra picked

        let entries = vec![
            tier_entry(157, Tier::SPlus, 51.8, 11.2, 18.4),
            tier_entry(105, Tier::A, 52.1, 6.0, 12.0),
            tier_entry(134, Tier::S, 51.2, 9.0, 10.5),
            tier_entry(711, Tier::S, 51.5, 5.4, 4.2),
        ];

        let bans = draft_view_candidates(&draft, &entries, &[], &catalog, "", true, Role::Mid);
        assert_eq!(bans.len(), 2);
        assert_eq!(bans[0].champion_id, ChampionId(157));
        assert!((bans[0].ban_rate - 18.4).abs() < f32::EPSILON);
        assert!(!bans.iter().any(|c| c.champion_id == ChampionId(105)));
        assert!(!bans.iter().any(|c| c.champion_id == ChampionId(134)));
    }

    #[test]
    fn draft_view_candidates_picks_preserve_pool_tier_and_delta_order() {
        let catalog = test_catalog();
        let mut draft = create_empty_draft(GameMode::RankedSolo);
        draft.ally_bans.push(ChampionId(157));
        draft.recommendations = vec![
            DraftRecommendation {
                champion_id: ChampionId(711),
                score: 0.72,
                predicted_win_rate: 51.4,
                in_champion_pool: false,
                reasons: vec!["Anti-dive fear".into()],
            },
            DraftRecommendation {
                champion_id: ChampionId(103),
                score: 0.85,
                predicted_win_rate: 52.4,
                in_champion_pool: true,
                reasons: vec!["Follow-up for Vi".into()],
            },
        ];

        let entries = vec![
            tier_entry(103, Tier::SPlus, 52.4, 14.0, 6.1),
            tier_entry(711, Tier::S, 51.4, 6.2, 3.2),
            tier_entry(157, Tier::A, 50.5, 11.0, 18.4),
        ];

        let picks = draft_view_candidates(
            &draft,
            &entries,
            &[ChampionId(103)],
            &catalog,
            "",
            false,
            Role::Mid,
        );
        assert_eq!(picks.len(), 2);
        assert_eq!(picks[0].champion_id, ChampionId(103));
        assert_eq!(picks[0].tier, Tier::SPlus);
        assert!(picks[0].in_pool);
        assert!(picks[0].delta > picks[1].delta);
        assert!(!picks.iter().any(|c| c.champion_id == ChampionId(157)));
    }
}
