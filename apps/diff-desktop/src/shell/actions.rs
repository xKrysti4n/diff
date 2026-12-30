use std::hash::{Hash, Hasher};
use std::sync::Arc;

use diff_types::{
    AppPhase, ChampionId, DraftSessionPhase, DraftState, FeedbackSubmission, GameMode,
    LiveGameState, MockScenario, RankTier, Role, RunePageSetup, TierListFilter, UserConfig,
};
use gpui::{Context, point, px};

use crate::data::{CatalogIndex, UpdateStatus};
use crate::models::{
    AppTab, ChampionTab, DraftPhaseTab, DraftPickerTarget, auto_phase_tab_for_session,
    create_empty_draft, create_sample_draft, draft_from_live_game,
};
use crate::shell::DiffDesktopShell;
use crate::views::builds::model::{
    BuildHistorySnapshot, BuildRankFilter, build_choices, build_diff_count, ordered_spell_pair,
    spell_pair_options, suggested_variant_for_matchup,
};

fn draft_analysis_signature(draft: &DraftState, active_role: Role) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    draft.mode.hash(&mut hasher);
    active_role.hash(&mut hasher);
    for s in &draft.allies {
        s.cell_id.hash(&mut hasher);
        s.champion_id.hash(&mut hasher);
        s.assigned_role.hash(&mut hasher);
        s.completed.hash(&mut hasher);
        s.is_hovering.hash(&mut hasher);
    }
    for s in &draft.enemies {
        s.cell_id.hash(&mut hasher);
        s.champion_id.hash(&mut hasher);
        s.assigned_role.hash(&mut hasher);
        s.completed.hash(&mut hasher);
    }
    draft.ally_bans.hash(&mut hasher);
    draft.enemy_bans.hash(&mut hasher);
    draft.bench_champions.hash(&mut hasher);
    hasher.finish()
}

impl DiffDesktopShell {
    fn is_update_blocked_by_game(&self) -> bool {
        matches!(
            self.snapshot.phase,
            AppPhase::InGame | AppPhase::ChampSelect
        )
    }

    pub fn fetch_tier_list(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        let (seq, filter) = self.tl_model.begin_request();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_tier_list(filter).await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                if view.tl_model.apply_response(seq, res, &view.catalog) {
                    view.reset_tl_scroll();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn load_champion_build(
        &mut self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        cx: &mut Context<Self>,
    ) {
        self.champ_req_seq = self.champ_req_seq.wrapping_add(1);
        let seq = self.champ_req_seq;
        self.champ_loading = true;
        self.champ_synced_runes = false;
        self.champ_imported_build = false;
        self.champ_selected_core_idx = 0;
        self.champ_custom_perks = None;
        self.champ_hovered_item = None;
        self.champ_tab = ChampionTab::Overview;
        self.champ_selected_opponent = None;
        self.champ_selected_spell_idx = 0;
        self.champ_custom_route = [None; 6];
        self.champ_saved_routes.clear();
        self.champ_sets_list_open = false;
        self.champ_preview_slot = None;
        self.champ_skill_popup_hovered = false;
        self.champ_skill_popup_pinned = false;
        self.champ_skill_hovered_level = None;
        self.champ_comparing_original = false;
        self.champ_compare_space_held = false;
        self.champ_rank_menu_open = false;
        self.champ_opponent_menu_open = false;
        self.champ_undo_stack.clear();
        self.champ_redo_stack.clear();
        self.champ_min_rank = BuildRankFilter::from_rank_tier(self.tl_model.rank);
        self.champ_scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_champion_build(champion_id, mode, role).await })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                if view.champ_req_seq != seq {
                    return;
                }
                view.champ_loading = false;
                match res {
                    Ok(build) => {
                        view.champ_build = Some(build);
                    }
                    Err(err) => {
                        view.show_toast(format!("Build load failed: {err}"), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_active_champion_runes(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        let mut runes: RunePageSetup = build.runes.clone();
        if let Some(custom) = &self.champ_custom_perks {
            runes.selected_perk_ids = custom.clone();
        }
        let cid = build.champion_id;
        let spell_options = spell_pair_options(&build);
        let active_pair = spell_options
            .get(self.champ_selected_spell_idx)
            .map(|s| s.spells)
            .unwrap_or(build.summoner_spells);
        let ordered_pair = ordered_spell_pair(active_pair, self.champ_swap_spells_df);
        let spells = if self.config.auto_import_spells || self.champ_selected_spell_idx > 0 {
            Some(ordered_pair)
        } else {
            None
        };
        self.champ_importing_runes = true;
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .import_custom_setup(cid, runes, spells, None, None, None)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                view.champ_importing_runes = false;
                match res {
                    Ok(msg) => {
                        view.champ_synced_runes = true;
                        view.show_toast(msg, cx);
                    }
                    Err(err) => view.show_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_active_champion_build(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        let cid = build.champion_id;
        let mode = build.mode;
        let role = build.role;
        let core_items = if self.champ_custom_route.iter().any(Option::is_some) {
            let custom: Vec<_> = self.champ_custom_route.into_iter().flatten().collect();
            if custom.is_empty() {
                Self::selected_core_items(&build, self.champ_selected_core_idx)
            } else {
                Some(custom)
            }
        } else {
            Self::selected_core_items(&build, self.champ_selected_core_idx)
        };
        self.champ_importing_build = true;
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .import_champion_build(cid, mode, role, core_items)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                view.champ_importing_build = false;
                match res {
                    Ok(msg) => {
                        view.champ_imported_build = true;
                        view.show_toast(msg, cx);
                    }
                    Err(err) => view.show_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn import_active_champion_spells(&mut self, cx: &mut Context<Self>) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        self.champ_importing_spells = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .import_champion_spells(build.champion_id, build.mode, build.role)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Worker error: {e}")));
            let _ = this.update(cx, |view, cx| {
                view.champ_importing_spells = false;
                match res {
                    Ok(msg) => view.show_toast(msg, cx),
                    Err(err) => view.show_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn ensure_draft_ready(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.snapshot.draft.clone() {
            self.sync_live_draft(live, cx);
            return;
        }
        if let Some(lg) = self.snapshot.live_game.clone() {
            self.sync_live_ingame(&lg, cx);
            return;
        }
        if !self.draft_seeded && !self.catalog.champion_list.is_empty() {
            self.draft_seeded = true;
            self.draft = create_sample_draft(&self.catalog);
        }
        self.reanalyze_draft(cx);
        self.load_draft_tier_list(cx);
    }

    pub fn clear_live_draft_session(&mut self, cx: &mut Context<Self>) {
        let was_live = self.draft_live_session_active || self.draft_live_roster_backup.is_some();
        self.draft_live_session_active = false;
        self.draft_in_game = false;
        self.draft_last_session_phase = DraftSessionPhase::Unknown;
        self.draft_last_local_locked = false;
        self.draft_last_live_local_champ = None;
        self.draft_last_analysis_sig = None;
        self.draft_live_roster_backup = None;
        self.draft_action_pending = false;
        self.draft_sheet_synced = false;
        if was_live {
            self.draft_build_seq = self.draft_build_seq.wrapping_add(1);
            self.draft_analyze_seq = self.draft_analyze_seq.wrapping_add(1);
            self.draft_build_loading = false;
            self.draft_matchup_key = None;
            self.draft_matchups.clear();
            self.draft_sort = crate::models::DraftSort::Fit;
            self.draft_analyzed = None;
            self.draft_seeded = false;
            self.draft = create_empty_draft(self.config.preferred_mode);
            self.draft_phase_tab = DraftPhaseTab::Pick;
            self.draft_active_role = self.draft_local_role;
            self.draft_selected_champ = None;
            self.draft_ally_selected_champ = None;
            self.draft_selected_ban = None;
            self.draft_tier_loaded_key = None;
            self.draft_build = None;
            self.draft_local_build_champ = None;
            cx.notify();
        }
    }

    pub fn sync_live_draft(&mut self, live: DraftState, cx: &mut Context<Self>) {
        self.draft_in_game = false;
        let is_new_session = !self.draft_live_session_active;
        let was_helping_ally = self.draft_active_role != self.draft_local_role;

        self.draft_live_session_active = true;
        self.draft_seeded = true;

        let local_slot = live.allies.iter().find(|s| s.is_local_player);
        let local_locked = local_slot.is_some_and(|s| s.completed && s.champion_id.is_some());
        if let Some(r) = local_slot.and_then(|s| s.assigned_role) {
            self.draft_local_role = r;
            if is_new_session || !was_helping_ally {
                self.draft_active_role = r;
            }
        }

        let phase_changed = is_new_session || live.session_phase != self.draft_last_session_phase;
        let just_locked_in = local_locked && !self.draft_last_local_locked;
        if (phase_changed || just_locked_in)
            && let Some(next_tab) = auto_phase_tab_for_session(&live)
        {
            self.draft_phase_tab = next_tab;
            self.draft_scroll.set_offset(point(px(0.), px(0.)));
            if next_tab == DraftPhaseTab::Build {
                self.draft_active_role = self.draft_local_role;
                self.draft_ally_selected_champ = None;
            }
        }
        self.draft_last_session_phase = live.session_phase;
        self.draft_last_local_locked = local_locked;

        // Only update selected champion when the League Client's local champion actually changes
        // so unrelated WS ticks (e.g. enemy picks/bans/timer) don't clobber candidate previews.
        let live_local_changed = live.local_champion != self.draft_last_live_local_champ;
        if is_new_session || (live_local_changed && live.local_champion.is_some()) {
            self.draft_selected_champ = live.local_champion;
        }
        self.draft_last_live_local_champ = live.local_champion;

        let sig = draft_analysis_signature(&live, self.draft_active_role);
        let needs_analyze = is_new_session
            || self.draft_analyzed.is_none()
            || self.draft_last_analysis_sig != Some(sig);

        let tier_role = if matches!(live.mode, GameMode::RankedSolo | GameMode::Normal) {
            Some(self.draft_active_role)
        } else {
            None
        };
        let needs_tier = is_new_session
            || self.draft_tier_entries.is_empty()
            || self.draft_tier_loaded_key != Some((live.mode, tier_role));

        self.draft_live_roster_backup = Some(live.clone());
        self.draft = live;

        if needs_analyze {
            self.draft_last_analysis_sig = Some(sig);
            self.reanalyze_draft(cx);
        }
        if needs_tier {
            self.load_draft_tier_list(cx);
        }
        if let Some(cid) = self.draft.local_champion.or(self.draft_selected_champ) {
            let build_matches = self.draft_build.as_ref().is_some_and(|b| {
                b.champion_id == cid
                    && b.mode == self.draft.mode
                    && (!matches!(self.draft.mode, GameMode::RankedSolo | GameMode::Normal)
                        || b.role == Some(self.draft_local_role))
            });
            if !build_matches && !self.draft_build_loading {
                self.load_draft_build(cid, cx);
            }
        }
    }

    pub fn sync_live_ingame(&mut self, live: &LiveGameState, cx: &mut Context<Self>) {
        let first_ingame = !self.draft_in_game;
        self.draft_in_game = true;

        self.draft_live_session_active = true;
        self.draft_seeded = true;
        if let Some(r) = live.local_role {
            self.draft_local_role = r;
            self.draft_active_role = r;
        }

        let synthesized = draft_from_live_game(
            live,
            self.draft_live_roster_backup.as_ref().or(Some(&self.draft)),
        );
        if live.champion_id.0 > 0 {
            self.draft_selected_champ = Some(live.champion_id);
        }
        if first_ingame {
            self.draft_phase_tab = DraftPhaseTab::InGame;
            self.draft_active_role = self.draft_local_role;
            self.draft_ally_selected_champ = None;
        }

        let sig = draft_analysis_signature(&synthesized, self.draft_active_role);
        let needs_analyze =
            self.draft_analyzed.is_none() || self.draft_last_analysis_sig != Some(sig);

        self.draft = synthesized;
        if needs_analyze {
            self.draft_last_analysis_sig = Some(sig);
            self.reanalyze_draft(cx);
        }
        if live.champion_id.0 > 0 {
            let build_matches = self
                .draft_build
                .as_ref()
                .is_some_and(|b| b.champion_id == live.champion_id && b.mode == live.mode);
            if !build_matches && !self.draft_build_loading {
                self.load_draft_build(live.champion_id, cx);
            }
        }
    }

    pub fn reanalyze_draft(&mut self, cx: &mut Context<Self>) {
        self.draft_analyze_seq = self.draft_analyze_seq.wrapping_add(1);
        let seq = self.draft_analyze_seq;
        let draft = self.draft.clone();
        let role = Some(self.draft_active_role);
        self.draft_last_analysis_sig =
            Some(draft_analysis_signature(&draft, self.draft_active_role));
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.analyze_draft(draft, role).await })
                .await;
            if let Ok(Ok(analyzed)) = res {
                let _ = this.update(cx, |view, cx| {
                    if view.draft_analyze_seq != seq {
                        return;
                    }
                    view.draft_analyzed = Some(analyzed);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_draft_tier_list(&mut self, cx: &mut Context<Self>) {
        self.draft_tier_seq = self.draft_tier_seq.wrapping_add(1);
        let seq = self.draft_tier_seq;
        let mode = self.draft.mode;
        let role = if matches!(mode, GameMode::RankedSolo | GameMode::Normal) {
            Some(self.draft_active_role)
        } else {
            None
        };
        self.draft_tier_loaded_key = Some((mode, role));
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .get_tier_list(TierListFilter {
                            mode,
                            role,
                            rank: RankTier::EmeraldPlus,
                            search: None,
                        })
                        .await
                })
                .await;
            if let Ok(Ok(list)) = res {
                let _ = this.update(cx, |view, cx| {
                    if view.draft_tier_seq != seq {
                        return;
                    }
                    view.draft_tier_entries = list;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn load_draft_build(&mut self, cid: ChampionId, cx: &mut Context<Self>) {
        self.draft_build_seq = self.draft_build_seq.wrapping_add(1);
        let seq = self.draft_build_seq;
        let same_champ = self.draft_local_build_champ == Some(cid)
            && self
                .draft_build
                .as_ref()
                .is_some_and(|b| b.champion_id == cid);
        self.draft_local_build_champ = Some(cid);
        self.draft_build_loading = true;
        if !same_champ {
            self.draft_build = None;
            self.champ_saved_routes.clear();
            self.champ_undo_stack.clear();
            self.champ_redo_stack.clear();
            self.champ_selected_opponent = None;
            // Reset per-champion build customizations only when switching to a different champion
            self.champ_selected_core_idx = 0;
            self.champ_custom_perks = None;
            self.champ_selected_spell_idx = 0;
            self.champ_custom_route = [None; 6];
            self.champ_sets_list_open = false;
            self.champ_preview_slot = None;
            self.champ_skill_popup_pinned = false;
            self.champ_skill_popup_hovered = false;
            self.champ_skill_hovered_level = None;
            self.champ_synced_runes = false;
            self.champ_imported_build = false;
            self.draft_sheet_synced = false;
            self.draft_setup_tab = crate::models::DraftSetupTab::Overview;
        }
        let mode = self.draft.mode;
        let role = if matches!(mode, GameMode::RankedSolo | GameMode::Normal) {
            Some(self.draft_local_role)
        } else {
            None
        };
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_champion_build(cid, mode, role).await })
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.draft_build_seq != seq {
                    return;
                }
                view.draft_build_loading = false;
                if let Ok(Ok(build)) = res {
                    view.draft_build = Some(build);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sync_draft_setup(&mut self, cx: &mut Context<Self>) {
        if self.draft_sheet_syncing || self.draft_build_loading {
            return;
        }
        let Some(build) = self.draft_build.clone() else {
            return;
        };
        let mut setup = build.runes.clone();
        if let Some(custom) = &self.champ_custom_perks {
            setup.selected_perk_ids = custom.clone();
        }
        let spell_options = crate::views::builds::model::spell_pair_options(&build);
        let spell_idx = if self.champ_selected_spell_idx < spell_options.len() {
            self.champ_selected_spell_idx
        } else {
            0
        };
        let raw_spells = spell_options
            .get(spell_idx)
            .map(|s| s.spells)
            .unwrap_or(build.summoner_spells);
        let spells = Some(crate::views::builds::model::ordered_spell_pair(
            raw_spells,
            self.champ_swap_spells_df,
        ));
        let choices = crate::views::builds::model::build_choices(&build);
        let slots = crate::views::builds::model::effective_six_slots(
            &build,
            choices.get(self.champ_selected_core_idx),
            &self.champ_custom_route,
        );
        let items: Vec<_> = slots.into_iter().flatten().collect();
        let core_items = (!items.is_empty()).then_some(items);
        let cid = build.champion_id;
        let mode = Some(build.mode);
        let role = build.role;
        self.draft_sheet_syncing = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .import_custom_setup(cid, setup, spells, mode, role, core_items)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.draft_sheet_syncing = false;
                match res {
                    Ok(msg) => {
                        view.draft_sheet_synced = true;
                        view.champ_synced_runes = true;
                        view.champ_imported_build = true;
                        view.show_toast(msg, cx);
                    }
                    Err(err) => view.show_toast(format!("Sync failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn execute_draft_lcu_action(
        &mut self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
        cx: &mut Context<Self>,
    ) {
        if self.draft_action_pending {
            return;
        }
        self.draft_action_pending = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    backend
                        .champ_select_action(action_id, champion_id, complete)
                        .await
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.draft_action_pending = false;
                match res {
                    Ok(msg) => view.show_toast(msg, cx),
                    Err(err) => view.show_toast(format!("Champ Select action failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn swap_draft_bench(&mut self, champion_id: ChampionId, cx: &mut Context<Self>) {
        if self.draft_action_pending {
            return;
        }
        self.draft_action_pending = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.bench_swap(champion_id).await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.draft_action_pending = false;
                match res {
                    Ok(msg) => view.show_toast(msg, cx),
                    Err(err) => view.show_toast(format!("Bench swap failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn assign_draft_target(
        &mut self,
        target: DraftPickerTarget,
        champ: Option<ChampionId>,
        cx: &mut Context<Self>,
    ) {
        match target {
            DraftPickerTarget::AllySlot(idx) => {
                if let Some(slot) = self.draft.allies.get_mut(idx) {
                    slot.champion_id = champ;
                    slot.completed = champ.is_some();
                    if slot.assigned_role == Some(self.draft_active_role)
                        && let Some(cid) = champ
                    {
                        self.load_draft_build(cid, cx);
                    }
                }
            }
            DraftPickerTarget::EnemySlot(idx) => {
                if let Some(slot) = self.draft.enemies.get_mut(idx) {
                    slot.champion_id = champ;
                    slot.completed = champ.is_some();
                }
            }
            DraftPickerTarget::AllyBan(idx) => match champ {
                Some(cid) => {
                    if idx < self.draft.ally_bans.len() {
                        self.draft.ally_bans[idx] = cid;
                    } else if self.draft.ally_bans.len() < 5 {
                        self.draft.ally_bans.push(cid);
                    }
                }
                None => {
                    if idx < self.draft.ally_bans.len() {
                        self.draft.ally_bans.remove(idx);
                    }
                }
            },
            DraftPickerTarget::EnemyBan(idx) => match champ {
                Some(cid) => {
                    if idx < self.draft.enemy_bans.len() {
                        self.draft.enemy_bans[idx] = cid;
                    } else if self.draft.enemy_bans.len() < 5 {
                        self.draft.enemy_bans.push(cid);
                    }
                }
                None => {
                    if idx < self.draft.enemy_bans.len() {
                        self.draft.enemy_bans.remove(idx);
                    }
                }
            },
        }
        self.reanalyze_draft(cx);
        cx.notify();
    }

    pub fn load_augment_tier_list(
        &mut self,
        champion_id: Option<ChampionId>,
        cx: &mut Context<Self>,
    ) {
        self.augments.loading = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.get_augment_tier_list(champion_id).await })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.augments.loading = false;
                if let Ok(Ok(list)) = res {
                    view.augments.recs = list;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn update_user_config(&mut self, next: UserConfig, cx: &mut Context<Self>) {
        self.tray.set_minimize_to_tray(next.minimize_to_tray);
        self.config = next.clone();
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.update_user_config(next).await })
                .await;
            if let Ok(Ok(saved)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.tray.set_minimize_to_tray(saved.minimize_to_tray);
                    view.config = saved;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_pin_champion(&mut self, cid: ChampionId, cx: &mut Context<Self>) {
        let mut next = self.config.clone();
        let cname = self.catalog.champion_name(cid);
        let msg = if let Some(pos) = next.favorite_champions.iter().position(|&id| id == cid) {
            next.favorite_champions.remove(pos);
            format!("{cname} unpinned")
        } else {
            next.favorite_champions.insert(0, cid);
            format!("{cname} pinned")
        };
        self.update_user_config(next, cx);
        self.show_toast(msg, cx);
    }

    pub fn apply_mock_scenario(&mut self, scenario: MockScenario, cx: &mut Context<Self>) {
        self.mock_scenario = scenario;
        self.active_dialog = None;
        if scenario != MockScenario::AramMayhemInGame {
            self.augments.clear_detected_on_disconnect();
        }
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.apply_mock_scenario(scenario).await })
                .await;
            if let Ok(Ok(snap)) = res {
                let _ = this.update(cx, |view, cx| {
                    view.snapshot = snap.clone();
                    match scenario {
                        MockScenario::AramMayhemInGame => {
                            view.mode = GameMode::AramMayhem;
                            view.augments.champion_filter = Some(ChampionId(222));
                            view.load_augment_tier_list(Some(ChampionId(222)), cx);
                            view.navigate(AppTab::Augments, None, None, cx);
                            view.show_toast("Simulated ARAM Mayhem in-game roll", cx);
                        }
                        MockScenario::RankedChampSelect => {
                            view.mode = GameMode::RankedSolo;
                            if let Some(d) = snap.draft {
                                view.sync_live_draft(d, cx);
                            }
                            view.navigate(AppTab::Draft, None, None, cx);
                            view.show_toast("Simulated Ranked Champ Select", cx);
                        }
                        MockScenario::AramMayhemChampSelect => {
                            view.mode = GameMode::AramMayhem;
                            if let Some(d) = snap.draft {
                                view.sync_live_draft(d, cx);
                            }
                            view.navigate(AppTab::Draft, None, None, cx);
                            view.show_toast("Simulated ARAM Mayhem Draft", cx);
                        }
                        MockScenario::Disconnected => {
                            view.augments.clear_detected_on_disconnect();
                            view.clear_live_draft_session(cx);
                            view.show_toast("Mock off", cx);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn refresh_lcu_status(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let lcu = backend.get_lcu_status().await.ok();
                    let fixtures = backend.list_fixtures().await.unwrap_or_default();
                    (lcu, fixtures)
                })
                .await;
            if let Ok((lcu, fixtures)) = res {
                let _ = this.update(cx, |view, cx| {
                    let msg = match &lcu {
                        Some(st) if st.connected => {
                            format!("LCU connected (:{})", st.port.unwrap_or_default())
                        }
                        _ => "League Client not detected".into(),
                    };
                    view.lcu_status = lcu;
                    view.fixtures = fixtures;
                    view.show_toast(msg, cx);
                });
            }
        })
        .detach();
    }

    pub fn refresh_cache(&mut self, cx: &mut Context<Self>) {
        self.settings_refreshing = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let st = backend.initialize_catalog(true).await?;
                    let cat = backend.get_catalog().await?;
                    Ok::<_, String>((st, cat))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.settings_refreshing = false;
                match res {
                    Ok((status, cat)) => {
                        let patch = status.patch.clone();
                        view.cache_status = Some(status);
                        view.catalog = CatalogIndex::from_static(&cat);
                        view.show_toast(format!("Catalog refreshed ({patch})"), cx);
                    }
                    Err(err) => view.show_toast(format!("Refresh failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn record_fixture(&mut self, cx: &mut Context<Self>) {
        let label = self
            .settings_fixture_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let name = if label.is_empty() { None } else { Some(label) };
        self.settings_recording = true;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move {
                    let saved = backend.record_fixture(name).await?;
                    let list = backend.list_fixtures().await.unwrap_or_default();
                    Ok::<_, String>((saved, list))
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.settings_recording = false;
                match res {
                    Ok((saved, list)) => {
                        view.fixtures = list;
                        view.show_toast(format!("Recorded: {}", saved.name), cx);
                    }
                    Err(err) => view.show_toast(format!("Record failed: {err}"), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn replay_fixture(&mut self, id: String, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.replay_fixture(id).await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(snap) => {
                    view.snapshot = snap.clone();
                    if let Some(d) = snap.draft {
                        view.sync_live_draft(d, cx);
                        view.navigate(AppTab::Draft, None, None, cx);
                    }
                    view.show_toast("Fixture replayed", cx);
                }
                Err(err) => view.show_toast(format!("Replay failed: {err}"), cx),
            });
        })
        .detach();
    }

    pub fn launch_overlay(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.launch_overlay().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(msg) => {
                    view.overlay_running = true;
                    view.show_toast(msg, cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    pub fn stop_overlay(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.stop_overlay().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(msg) => {
                    view.overlay_running = false;
                    view.show_toast(msg, cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    pub fn toggle_overlay_lock(&mut self, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.toggle_overlay_click_through().await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| match res {
                Ok(locked) => {
                    view.overlay_click_through = locked;
                    view.show_toast("Toggled overlay click-through", cx);
                }
                Err(err) => view.show_toast(err, cx),
            });
        })
        .detach();
    }

    pub fn check_for_updates_on_startup(&mut self, cx: &mut Context<Self>) {
        if cfg!(test)
            || std::env::var("DIFF_NO_AUTO_UPDATE")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false)
        {
            return;
        }
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.check_for_updates().await })
                .await
                .unwrap_or_else(|e| UpdateStatus::Error(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                match &res {
                    UpdateStatus::Available {
                        version,
                        download_url,
                        ..
                    } => {
                        let can_self_update = download_url.is_some();
                        let version = version.clone();
                        view.update_state.status = res;
                        if view.config.auto_update && can_self_update {
                            view.show_toast(format!("Updating diff to v{version}â€¦"), cx);
                            view.download_and_install_update(cx);
                        } else {
                            view.show_toast(format!("Update v{version} available"), cx);
                        }
                    }
                    UpdateStatus::UpToDate => {
                        view.update_state.status = UpdateStatus::UpToDate;
                    }
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.update_state.status = UpdateStatus::Checking;
        cx.notify();
        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.check_for_updates().await })
                .await
                .unwrap_or_else(|e| UpdateStatus::Error(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                let toast_msg = match &res {
                    UpdateStatus::UpToDate => Some("You're on the latest version".to_string()),
                    UpdateStatus::Available { version, .. } => Some(format!(
                        "Update v{version} available â€” click Install & Restart"
                    )),
                    UpdateStatus::Error(e) => Some(e.clone()),
                    _ => None,
                };
                view.update_state.status = res;
                if let Some(m) = toast_msg {
                    view.show_toast(m, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn download_and_install_update(&mut self, cx: &mut Context<Self>) {
        let UpdateStatus::Available {
            version,
            download_url,
            signature_url,
            asset_name,
            is_installer,
            ..
        } = self.update_state.status.clone()
        else {
            return;
        };

        let Some(url) = download_url else {
            self.show_toast(
                "No signed Windows release asset found for this version.",
                cx,
            );
            return;
        };
        let asset = asset_name.unwrap_or_else(|| {
            if is_installer {
                format!("diff-{version}-setup.exe")
            } else {
                format!("diff-{version}-windows-x86_64-portable.zip")
            }
        });

        self.update_state.status = UpdateStatus::Downloading {
            version: version.clone(),
            progress: 0,
        };
        cx.notify();

        let (prog_tx, mut prog_rx) = tokio::sync::mpsc::unbounded_channel::<u8>();
        let rt = self.rt.clone();
        let rt_prog = self.rt.clone();
        let ver_for_prog = version.clone();

        cx.spawn(async move |this, cx| {
            loop {
                let next = rt_prog
                    .spawn(async move {
                        let p = prog_rx.recv().await;
                        (p, prog_rx)
                    })
                    .await;
                let Ok((Some(pct), next_rx)) = next else {
                    break;
                };
                prog_rx = next_rx;
                let alive = this.update(cx, |view, cx| {
                    if matches!(view.update_state.status, UpdateStatus::Downloading { .. }) {
                        view.update_state.status = UpdateStatus::Downloading {
                            version: ver_for_prog.clone(),
                            progress: pct,
                        };
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let backend = Arc::clone(&self.backend);
        cx.spawn(async move |this, cx| {
            let dl_res = rt
                .spawn(async move {
                    crate::updater::download_and_verify_update(
                        &url,
                        signature_url.as_deref(),
                        &asset,
                        move |pct| {
                            let _ = prog_tx.send(pct);
                        },
                    )
                    .await
                })
                .await
                .unwrap_or_else(|e| Err(format!("Download task failed: {e}")));

            match dl_res {
                Ok(path) => {
                    let apply_now = this
                        .update(cx, |view, cx| {
                            if view.is_update_blocked_by_game() {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!(
                                        "Update v{version} ready - installing after the match"
                                    ),
                                    cx,
                                );
                                cx.notify();
                                false
                            } else {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!("Installing verified v{version} and restarting..."),
                                    cx,
                                );
                                cx.notify();
                                true
                            }
                        })
                        .unwrap_or(false);

                    let mut should_apply = apply_now;
                    while !should_apply {
                        let wait = rt.spawn(async {
                            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                        });
                        if wait.await.is_err() {
                            return;
                        }
                        match this.update(cx, |view, cx| {
                            if view.is_update_blocked_by_game() {
                                false
                            } else {
                                view.update_state.status = UpdateStatus::Installing {
                                    version: version.clone(),
                                };
                                view.show_toast(
                                    format!(
                                        "Match ended - installing verified v{version} and restarting..."
                                    ),
                                    cx,
                                );
                                cx.notify();
                                true
                            }
                        }) {
                            Ok(true) => {
                                should_apply = true;
                            }
                            Ok(false) => continue,
                            Err(_) => return,
                        }
                    }

                    let launched = matches!(
                        this.update(cx, |view, cx| -> Result<(), ()> {
                            view.backend.shutdown_overlay_sync();
                            match crate::updater::launch_self_update(&path, is_installer) {
                                Ok(()) => {
                                    view.tray.set_allow_close(true);
                                    Ok(())
                                }
                                Err(err) => {
                                    view.update_state.status = UpdateStatus::Error(err.clone());
                                    view.show_toast(err, cx);
                                    cx.notify();
                                    Err(())
                                }
                            }
                        }),
                        Ok(Ok(()))
                    );
                    if !launched {
                        return;
                    }

                    // The updater is already waiting for this process to exit; now stop the
                    // companion service/overlay gracefully before closing the desktop window.
                    if backend.is_remote_service() {
                        let _ = rt
                            .spawn({
                                let backend = Arc::clone(&backend);
                                async move { backend.shutdown_service().await }
                            })
                            .await;
                    }
                    let _ = this.update(cx, |view, cx| {
                        view.tray.set_allow_close(true);
                        view.tray.destroy();
                        cx.quit();
                    });
                }
                Err(err) => {
                    let _ = this.update(cx, |view, cx| {
                        view.update_state.status = UpdateStatus::Error(err.clone());
                        view.show_toast(err, cx);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    pub fn submit_feedback(&mut self, cx: &mut Context<Self>) {
        let trimmed = self.feedback.message.trim().to_string();
        if trimmed.is_empty() {
            self.feedback.error = Some("Please describe your feedback first.".into());
            cx.notify();
            return;
        }
        self.feedback.submitting = true;
        self.feedback.error = None;
        let sub = FeedbackSubmission {
            category: self.feedback.category,
            message: trimmed,
            author: {
                let a = self.feedback.author.trim();
                if a.is_empty() {
                    None
                } else {
                    Some(a.to_string())
                }
            },
            include_diagnostics: self.feedback.include_diagnostics,
        };
        cx.notify();

        let backend = Arc::clone(&self.backend);
        let rt = self.rt.clone();
        cx.spawn(async move |this, cx| {
            let res = rt
                .spawn(async move { backend.submit_feedback(sub).await })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let _ = this.update(cx, |view, cx| {
                view.feedback.submitting = false;
                match res {
                    Ok(()) => {
                        view.feedback.sent = true;
                        view.feedback.message.clear();
                        view.active_dialog = None;
                        view.show_toast("Feedback sent to Discord", cx);
                    }
                    Err(err) => {
                        view.feedback.error = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    // ── BUILDS WORKSPACE ACTIONS (V5 PATYNA) ──

    pub(crate) fn champ_snapshot(&self) -> BuildHistorySnapshot {
        BuildHistorySnapshot {
            selected_core_idx: self.champ_selected_core_idx,
            selected_opponent: self.champ_selected_opponent,
            tab: self.champ_tab,
            custom_route: self.champ_custom_route,
            custom_perks: self.champ_custom_perks.clone(),
            selected_spell_idx: self.champ_selected_spell_idx,
            saved_routes: self.champ_saved_routes.clone(),
        }
    }

    pub(crate) fn champ_restore(&mut self, snap: BuildHistorySnapshot) {
        self.champ_selected_core_idx = snap.selected_core_idx;
        self.champ_selected_opponent = snap.selected_opponent;
        self.champ_tab = snap.tab;
        self.champ_custom_route = snap.custom_route;
        self.champ_custom_perks = snap.custom_perks;
        self.champ_selected_spell_idx = snap.selected_spell_idx;
        self.champ_saved_routes = snap.saved_routes;
        self.champ_sets_list_open = false;
        self.champ_preview_slot = None;
        self.champ_comparing_original = false;
        self.champ_compare_space_held = false;
        self.champ_opponent_menu_open = false;
        self.champ_rank_menu_open = false;
        self.champ_skill_popup_pinned = false;
        self.champ_skill_popup_hovered = false;
        self.champ_synced_runes = false;
        self.champ_imported_build = false;
    }

    pub(crate) fn champ_push_undo(&mut self) {
        let snap = self.champ_snapshot();
        if self.champ_undo_stack.last() != Some(&snap) {
            self.champ_undo_stack.push(snap);
            if self.champ_undo_stack.len() > 40 {
                self.champ_undo_stack.remove(0);
            }
            self.champ_redo_stack.clear();
        }
    }

    pub(crate) fn champ_undo(&mut self, cx: &mut Context<Self>) {
        let Some(prev) = self.champ_undo_stack.pop() else {
            return;
        };
        let cur = self.champ_snapshot();
        self.champ_redo_stack.push(cur);
        self.champ_restore(prev);
        self.show_toast("Change undone", cx);
    }

    pub(crate) fn champ_redo(&mut self, cx: &mut Context<Self>) {
        let Some(next) = self.champ_redo_stack.pop() else {
            return;
        };
        let cur = self.champ_snapshot();
        self.champ_undo_stack.push(cur);
        self.champ_restore(next);
        self.show_toast("Change restored", cx);
    }

    pub(crate) fn champ_diff_count(&self) -> usize {
        let Some(build) = self.champ_build.as_ref() else {
            return 0;
        };
        build_diff_count(
            &build.runes.selected_perk_ids,
            self.champ_custom_perks.as_deref(),
            self.champ_selected_spell_idx,
            &self.champ_custom_route,
        )
    }

    pub(crate) fn champ_remember_route(&mut self) {
        self.champ_saved_routes.insert(
            (self.champ_selected_opponent, self.champ_selected_core_idx),
            self.champ_custom_route,
        );
    }

    pub(crate) fn champ_recall_route(&mut self) {
        self.champ_custom_route = self
            .champ_saved_routes
            .get(&(self.champ_selected_opponent, self.champ_selected_core_idx))
            .copied()
            .unwrap_or([None; 6]);
        self.champ_sets_list_open = false;
        self.champ_preview_slot = None;
    }

    pub(crate) fn active_build_for_editor(&self) -> Option<&diff_types::ChampionBuild> {
        if self.nav.current().tab == AppTab::Draft {
            self.draft_build.as_ref()
        } else {
            self.champ_build.as_ref()
        }
    }

    pub(crate) fn select_build_variant(&mut self, idx: usize, cx: &mut Context<Self>) {
        let on_draft = self.nav.current().tab == AppTab::Draft;
        let Some(build) = self.active_build_for_editor() else {
            return;
        };
        let choices = build_choices(build);
        if idx >= choices.len() {
            return;
        }
        let on_overview = if on_draft {
            self.draft_setup_tab == crate::models::DraftSetupTab::Overview
        } else {
            self.champ_tab == ChampionTab::Overview
        };
        if self.champ_selected_core_idx == idx && on_overview {
            return;
        }
        self.champ_push_undo();
        self.champ_remember_route();
        self.champ_selected_core_idx = idx;
        self.champ_recall_route();
        if on_draft {
            self.draft_setup_tab = crate::models::DraftSetupTab::Overview;
            self.draft_sheet_synced = false;
        } else {
            self.champ_tab = ChampionTab::Overview;
        }
        self.champ_synced_runes = false;
        self.champ_imported_build = false;
        cx.notify();
    }

    pub(crate) fn select_build_opponent(
        &mut self,
        opponent_id: Option<ChampionId>,
        cx: &mut Context<Self>,
    ) {
        let Some(build) = self.champ_build.clone() else {
            return;
        };
        let choices = build_choices(&build);
        self.champ_push_undo();
        self.champ_remember_route();
        self.champ_selected_opponent = opponent_id;
        self.champ_selected_core_idx = opponent_id
            .and_then(|oid| build.matchups.iter().find(|m| m.opponent_id == oid))
            .map(|m| suggested_variant_for_matchup(m, &choices))
            .unwrap_or(0);
        self.champ_recall_route();
        self.champ_tab = ChampionTab::Overview;
        self.champ_opponent_menu_open = false;
        self.champ_synced_runes = false;
        self.champ_imported_build = false;
        cx.notify();
    }

    pub(crate) fn open_opponent_menu(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.champ_rank_menu_open = false;
        self.champ_mode_menu_open = false;
        self.champ_skill_popup_pinned = false;
        self.champ_skill_popup_hovered = false;
        self.champ_opponent_menu_open = true;
        self.champ_opponent_search.clear();
        self.champ_opponent_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn confirm_first_opponent_match(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(build) = self.champ_build.as_ref() else {
            return;
        };
        let q = crate::data::normalize_query(self.champ_opponent_search.trim());
        if q.is_empty() {
            self.select_build_opponent(None, cx);
            window.focus(&self.root_focus, cx);
            return;
        }
        if let Some(m) = build.matchups.iter().find(|m| {
            crate::data::normalize_query(&self.catalog.champion_name(m.opponent_id)).contains(&q)
        }) {
            let oid = m.opponent_id;
            self.select_build_opponent(Some(oid), cx);
            window.focus(&self.root_focus, cx);
        }
    }

    pub(crate) fn select_build_rank(&mut self, rank: BuildRankFilter, cx: &mut Context<Self>) {
        self.champ_min_rank = rank;
        self.champ_rank_menu_open = false;
        if let Some(rtier) = rank.to_rank_tier()
            && self.tl_model.select_rank(rtier)
        {
            self.fetch_tier_list(cx);
        }
        let games = self
            .champ_build
            .as_ref()
            .map(|b| b.analytics.total_games)
            .unwrap_or(0);
        if games > 0 {
            self.show_toast(
                format!("{} · {} games", rank.label(), crate::data::fmt_int(games)),
                cx,
            );
        } else {
            self.show_toast(rank.label().to_string(), cx);
        }
    }
}
