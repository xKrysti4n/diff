//! Draft keeps team rosters and estimates visible while the active phase scrolls.

mod deck;
mod lineup;
mod setup_ingame;

use diff_graphics::ImageLookup;
use diff_types::{AppPhase, ChampionId, DraftSessionPhase, DraftState, GameMode, Role};
use diff_ui::{
    FONT_DISPLAY, FONT_MONO, FONT_SANS, PATYNA_ACCENT, PATYNA_BASE, PATYNA_COAL, PATYNA_GOLD_TEXT,
    PATYNA_HOVER, PATYNA_IMPORT_BG, PATYNA_RAISED, PATYNA_SELECTED_ROW, PATYNA_SURFACE,
    PATYNA_TEXT_MUTED, PATYNA_TEXT_PRIMARY, PATYNA_TEXT_SECONDARY, black_a, c, c_alpha, game_icon,
    patyna_border, patyna_frame, patyna_tier_hex, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, MouseButton, ObjectFit, SharedString, div, img,
    linear_color_stop, linear_gradient, point, px, relative, svg,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;

use crate::data::{fmt_pct, mode_label, role_label, tier_label};
use crate::models::{
    DraftCandidate, DraftPhaseTab, DraftPickerTarget, DraftSetupTab, DraftSort, PaletteMode,
    create_empty_draft, create_sample_draft, draft_view_candidates, map_team_to_five_roles,
    role_column_index,
};
use crate::shell::DiffDesktopShell;
use crate::views::builds::model::{
    build_choices, default_six_slots, effective_six_slots, ordered_spell_pair, spell_pair_options,
};
use crate::views::builds::overview::OverviewRenderCtx;
use crate::views::tierlist::landscape::patyna_backdrop_geometry;

pub use crate::views::shared::{
    ability_icon_url, fmt_compact_games as fmt_compact_draft, rune_style_meta as draft_style_meta,
    wr_color as wr_color_draft,
};

pub(super) const ROLES_FIVE: [Role; 5] =
    [Role::Top, Role::Jungle, Role::Mid, Role::Adc, Role::Support];
pub(super) const BLUE_TEAM_HEX: u32 = 0x88c9ff;
pub(super) const RED_TEAM_HEX: u32 = 0xffab91;

pub(super) fn splash_url(key: &str) -> String {
    format!("https://ddragon.leagueoflegends.com/cdn/img/champion/splash/{key}_0.jpg")
}

pub(super) struct DraftRenderState {
    pub view_draft: DraftState,
    pub is_role_mode: bool,
    pub helping_ally: bool,
    pub effective_phase: DraftPhaseTab,
    pub base_win_prob: f32,
    pub projected_win_prob: f32,
    pub effective_delta: f32,
    pub candidates: Vec<DraftCandidate>,
    pub selected_candidate: Option<DraftCandidate>,
    pub local_champ_id: ChampionId,
    pub active_preview_champ: Option<(Role, ChampionId)>,
    pub enemy_lane_champ: Option<diff_types::ChampionSummary>,
    pub is_live: bool,
}

impl DiffDesktopShell {
    fn compute_draft_state(&mut self, cx: &mut Context<Self>) -> DraftRenderState {
        let view_draft: DraftState = self
            .draft_analyzed
            .clone()
            .unwrap_or_else(|| self.draft.clone());
        let is_live = self.snapshot.draft.is_some() || self.snapshot.live_game.is_some();
        let is_role_mode = matches!(self.draft.mode, GameMode::RankedSolo | GameMode::Normal);
        let helping_ally = is_role_mode
            && self.draft_active_role != self.draft_local_role
            && matches!(
                self.draft_phase_tab,
                DraftPhaseTab::Pick | DraftPhaseTab::Build
            );

        // When helping an ally, always show the Picks card grid for that ally's role
        let effective_phase = if helping_ally {
            DraftPhaseTab::Pick
        } else {
            self.draft_phase_tab
        };
        let for_ban = effective_phase == DraftPhaseTab::Ban;

        let has_any_locked = self.draft.allies.iter().any(|s| s.champion_id.is_some())
            || self.draft.enemies.iter().any(|s| s.champion_id.is_some());
        let base_win_prob = if has_any_locked {
            view_draft.win_probability.unwrap_or(50.0)
        } else {
            50.0
        };

        let mut candidates = draft_view_candidates(
            &view_draft,
            &self.draft_tier_entries,
            &self.config.favorite_champions,
            &self.catalog,
            &self.draft_search,
            for_ban,
            self.draft_active_role,
        );
        if !for_ban && self.draft_pool_only {
            candidates.retain(|c| c.in_pool);
        }

        let aligned_allies =
            map_team_to_five_roles(&self.draft.allies, &self.catalog, is_role_mode);
        let aligned_enemies =
            map_team_to_five_roles(&self.draft.enemies, &self.catalog, is_role_mode);

        let local_slot = self
            .draft
            .allies
            .iter()
            .find(|s| s.is_local_player)
            .or_else(|| {
                if is_role_mode {
                    aligned_allies[role_column_index(self.draft_local_role)]
                } else {
                    self.draft.allies.first()
                }
            });
        let active_slot = if is_role_mode {
            aligned_allies[role_column_index(self.draft_active_role)]
        } else {
            local_slot
        };

        let local_slot_champ = local_slot
            .and_then(|s| s.champion_id)
            .or(self.draft.local_champion);
        let local_slot_locked = local_slot.is_some_and(|s| s.completed && s.champion_id.is_some());
        let active_slot_locked =
            active_slot.is_some_and(|s| s.completed && s.champion_id.is_some());

        let matchup_role = if helping_ally {
            self.draft_active_role
        } else {
            self.draft_local_role
        };
        let enemy_lane_champ = if is_role_mode {
            aligned_enemies[role_column_index(matchup_role)]
                .and_then(|s| s.champion_id)
                .and_then(|cid| self.catalog.champions.get(&cid).cloned())
        } else {
            None
        };

        let matchup_key = enemy_lane_champ
            .as_ref()
            .map(|enemy| (self.draft.mode, matchup_role, enemy.id));
        if self.draft_matchup_key != matchup_key {
            self.draft_matchup_key = matchup_key;
            self.draft_matchups.clear();
            if self.draft_sort == DraftSort::Counter {
                self.draft_sort = DraftSort::Fit
            }
            if let Some((mode, role, id)) = matchup_key {
                let backend = self.backend.clone();
                let rt = self.rt.clone();
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(build)) = rt
                        .spawn(
                            async move { backend.get_champion_build(id, mode, Some(role)).await },
                        )
                        .await
                    {
                        let _ = this.update(cx, |view, cx| {
                            if view.draft_matchup_key == matchup_key {
                                view.draft_matchups = build.matchups;
                                cx.notify();
                            }
                        });
                    }
                })
                .detach();
            }
        }
        if !for_ban {
            match self.draft_sort {
                DraftSort::Fit => {}
                DraftSort::Meta => candidates.sort_by(|a, b| b.win_rate.total_cmp(&a.win_rate)),
                DraftSort::Counter => {
                    let rates: std::collections::HashMap<_, _> = self
                        .draft_matchups
                        .iter()
                        .map(|m| (m.opponent_id, m.win_rate))
                        .collect();
                    candidates.retain(|c| rates.contains_key(&c.champion_id));
                    candidates
                        .sort_by(|a, b| rates[&a.champion_id].total_cmp(&rates[&b.champion_id]));
                }
            }
        }
        let selected_id_pref = if for_ban {
            self.draft_selected_ban
        } else if helping_ally {
            self.draft_ally_selected_champ
        } else {
            self.draft_selected_champ
        };

        let selected_candidate = selected_id_pref
            .and_then(|cid| candidates.iter().find(|c| c.champion_id == cid).cloned())
            .or_else(|| candidates.first().cloned());

        // Resolve the local player's champion for Setup / In-game / Quick Setup
        let local_champ_id = local_slot_champ
            .filter(|_| local_slot_locked)
            .or_else(|| {
                if effective_phase == DraftPhaseTab::Pick && !helping_ally {
                    selected_candidate.as_ref().map(|c| c.champion_id)
                } else {
                    None
                }
            })
            .or(self.draft_selected_champ)
            .or(local_slot_champ)
            .or_else(|| {
                if !for_ban && !helping_ally {
                    selected_candidate.as_ref().map(|c| c.champion_id)
                } else {
                    None
                }
            })
            .unwrap_or(ChampionId(103));

        // Keep local player's build loaded (never overwritten by browsing ally suggestions)
        let needs_build_load = match self.draft_build.as_ref() {
            Some(b) => {
                b.champion_id != local_champ_id
                    || b.mode != self.draft.mode
                    || (is_role_mode && b.role != Some(self.draft_local_role))
            }
            None => self.draft_local_build_champ != Some(local_champ_id),
        };
        if needs_build_load && !self.draft_build_loading {
            self.load_draft_build(local_champ_id, cx);
        }

        let is_active_locked = !for_ban && active_slot_locked;

        let effective_delta = match effective_phase {
            DraftPhaseTab::Ban => 0.0,
            DraftPhaseTab::Pick => {
                if is_active_locked {
                    0.0
                } else {
                    selected_candidate.as_ref().map(|c| c.delta).unwrap_or(0.0)
                }
            }
            DraftPhaseTab::Build | DraftPhaseTab::InGame => {
                // Keep the estimated shift from the selected local pick if not locked in yet
                if local_slot_locked {
                    0.0
                } else {
                    self.draft_selected_champ
                        .and_then(|cid| candidates.iter().find(|c| c.champion_id == cid))
                        .map(|c| c.delta)
                        .unwrap_or(0.0)
                }
            }
        };
        let projected_win_prob = (base_win_prob + effective_delta).clamp(15.0, 85.0);

        let active_preview_champ =
            if is_role_mode && effective_phase == DraftPhaseTab::Pick && !active_slot_locked {
                selected_candidate
                    .as_ref()
                    .map(|c| (self.draft_active_role, c.champion_id))
            } else if is_role_mode
                && !helping_ally
                && !local_slot_locked
                && effective_phase != DraftPhaseTab::Ban
            {
                Some((self.draft_local_role, local_champ_id))
            } else {
                None
            };

        DraftRenderState {
            view_draft,
            is_role_mode,
            helping_ally,
            effective_phase,
            base_win_prob,
            projected_win_prob,
            effective_delta,
            candidates,
            selected_candidate,
            local_champ_id,
            active_preview_champ,
            enemy_lane_champ,
            is_live,
        }
    }

    pub fn render_draft_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let vp_w = self.last_width;
        let show_valleys = vp_w >= 1400.0;
        let geom = patyna_backdrop_geometry(vp_w);
        let pad = if vp_w < 1190. {
            6.
        } else if show_valleys {
            0.0
        } else if vp_w > 1010.0 {
            24.0
        } else if vp_w > 840.0 {
            18.0
        } else {
            14.0
        };
        let center_w = if show_valleys {
            (vp_w * 0.86).round()
        } else {
            vp_w
        };
        let compact = center_w - pad * 2. < 1190.;
        let wide = center_w - pad * 2. >= 1420.;

        let state = self.compute_draft_state(cx);

        // ── Masthead over Patyna landscape ──
        let masthead = self.df_render_masthead(&state, geom.mast_h, pad, compact, cx);

        // ── Sheet Toolbar (.tools) ──
        let toolbar = self.df_render_toolbar(&state, compact, cx);

        // ── Pinned Top Lineup + Optional ARAM Bench + Persistent Win Probability Bar ──
        let left = self.df_render_team(&state, compact, false, cx);
        let right = self.df_render_team(&state, compact, true, cx);
        let bench_bar = self.df_render_bench_bar(&state, cx);
        let win_bar = self.df_render_win_bar(&state, compact);

        // ── Phase Body ──
        let body: AnyElement = match state.effective_phase {
            DraftPhaseTab::Ban | DraftPhaseTab::Pick => {
                self.df_render_ban_pick_body(&state, compact, wide, cx)
            }
            DraftPhaseTab::Build => self.df_render_setup_body(&state, compact, wide, cx),
            DraftPhaseTab::InGame => self.df_render_ingame_body(&state, compact, cx),
        };

        // ── Bottom Action Bar inside Sheet ──
        let action_bar = self.df_render_action_bar(&state, compact, cx);

        // ── Under-sheet caption ──
        let under_caption = self.df_render_under_caption(&state);

        let sheet = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .rounded(px(10.0))
            .bg(c(PATYNA_COAL))
            .border_1()
            .border_color(patyna_frame())
            .overflow_hidden()
            .shadow(vec![BoxShadow {
                color: black_a(0.32),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .flex()
            .flex_col()
            .child(toolbar)
            .when_some(bench_bar, |el, b| el.child(b))
            .child(win_bar)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(8.))
                    .child(left)
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .overflow_hidden()
                            .child(
                                div()
                                    .id("draft-patyna-scroll")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.draft_scroll)
                                    .flex()
                                    .flex_col()
                                    .child(body),
                            )
                            .child(Scrollbar::vertical(&self.draft_scroll)),
                    )
                    .child(right),
            )
            .child(action_bar);

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(PATYNA_BASE))
            .flex()
            .justify_center()
            // Unified animated Patyna landscape backdrop (absolute full-bleed layer)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(self.patyna_backdrop.clone()),
            )
            // Bounded foreground column with pinned masthead, lineup, win-bar & scrollable body
            .child(
                div()
                    .relative()
                    .h_full()
                    .min_h_0()
                    .w(px(center_w))
                    .px(px(pad))
                    .pb(px(12.0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(masthead)
                    .child(sheet)
                    .child(under_caption),
            )
            .into_any_element()
    }

    fn df_render_masthead(
        &self,
        state: &DraftRenderState,
        mast_h: f32,
        _pad: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kicker = if state.helping_ally {
            let slot_open = self
                .draft
                .allies
                .iter()
                .find(|s| s.assigned_role == Some(self.draft_active_role))
                .is_none_or(|s| s.champion_id.is_none());
            format!(
                "DRAFT  /  {}  /  {}",
                role_label(self.draft_active_role).to_uppercase(),
                if slot_open {
                    "OPEN ROLE"
                } else {
                    "ALTERNATIVE PICKS"
                }
            )
        } else if state.is_role_mode {
            format!(
                "{}  /  {}",
                mode_label(self.draft.mode).to_uppercase(),
                role_label(self.draft_local_role).to_uppercase()
            )
        } else {
            format!(
                "{}  /  LIVE DRAFT",
                mode_label(self.draft.mode).to_uppercase()
            )
        };

        let title = if state.helping_ally {
            format!("{} picks", role_label(self.draft_active_role))
        } else if state.is_live && self.snapshot.phase == AppPhase::InGame {
            let cname = self
                .catalog
                .champions
                .get(&state.local_champ_id)
                .map(|c| c.name.as_str())
                .unwrap_or("Match");
            format!("{cname} · In-game")
        } else if state.is_live && self.snapshot.phase == AppPhase::ChampSelect {
            match state.effective_phase {
                DraftPhaseTab::Ban => {
                    if self.draft.local_action_in_progress
                        && self.draft.local_action_type.as_deref() == Some("ban")
                    {
                        "Your turn to ban".to_string()
                    } else if self.draft.session_phase == DraftSessionPhase::Planning {
                        "Declare your pick".to_string()
                    } else {
                        "Ban phase".to_string()
                    }
                }
                DraftPhaseTab::Pick => {
                    if self.draft.local_action_in_progress
                        && self.draft.local_action_type.as_deref() == Some("pick")
                    {
                        "Your turn to pick".to_string()
                    } else if self
                        .draft
                        .allies
                        .iter()
                        .find(|s| s.is_local_player)
                        .is_some_and(|s| s.completed)
                    {
                        let cname = self
                            .catalog
                            .champions
                            .get(&state.local_champ_id)
                            .map(|c| c.name.as_str())
                            .unwrap_or("Champion");
                        format!("Locked in · {cname}")
                    } else {
                        "Waiting to pick".to_string()
                    }
                }
                DraftPhaseTab::Build => {
                    if self.draft.session_phase == DraftSessionPhase::Finalization {
                        "Final preparation".to_string()
                    } else {
                        "Prepare for lane".to_string()
                    }
                }
                DraftPhaseTab::InGame => {
                    if state.is_role_mode {
                        format!("{} lane plan", role_label(self.draft_local_role))
                    } else {
                        "Game plan".to_string()
                    }
                }
            }
        } else {
            match state.effective_phase {
                DraftPhaseTab::Ban => "Choose a ban".to_string(),
                DraftPhaseTab::Pick => "Your turn to pick".to_string(),
                DraftPhaseTab::Build => "Prepare for lane".to_string(),
                DraftPhaseTab::InGame => {
                    if state.is_role_mode {
                        format!("{} lane plan", role_label(self.draft_local_role))
                    } else {
                        "Game plan".to_string()
                    }
                }
            }
        };

        let local_role = self.draft_local_role;
        let return_label = if self.draft_phase_tab == DraftPhaseTab::Build {
            "← My build"
        } else {
            "← My pick"
        };

        let status_pill = if state.helping_ally {
            div()
                .id("df-mast-back-mine")
                .h(px(34.0))
                .px(px(14.0))
                .rounded(px(6.0))
                .bg(c(PATYNA_SURFACE))
                .border_1()
                .border_color(patyna_border())
                .cursor_pointer()
                .flex()
                .items_center()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.5))
                .text_color(c(PATYNA_ACCENT))
                .hover(|s| s.bg(c(PATYNA_HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.draft_active_role = local_role;
                    this.draft_ally_selected_champ = None;
                    this.draft_pool_only = false;
                    this.draft_search.clear();
                    this.draft_search_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    this.reanalyze_draft(cx);
                    this.load_draft_tier_list(cx);
                    cx.notify();
                }))
                .child(return_label)
                .into_any_element()
        } else {
            let (phase_label, phase_color) = if state.is_live {
                match self.snapshot.phase {
                    AppPhase::ChampSelect => {
                        let timer_suffix = self
                            .draft
                            .phase_time_left_ms
                            .filter(|&ms| ms > 0)
                            .map(|ms| format!(" · {}s", (ms / 1000).max(1)))
                            .unwrap_or_default();
                        if self.draft.local_action_in_progress {
                            (format!("YOUR TURN{timer_suffix}"), PATYNA_ACCENT)
                        } else {
                            (format!("LIVE LOBBY{timer_suffix}"), PATYNA_ACCENT)
                        }
                    }
                    AppPhase::InGame => {
                        let clock = self
                            .snapshot
                            .live_game
                            .as_ref()
                            .map(|lg| {
                                let t = lg.game_time_secs.max(0.0) as u32;
                                format!(" · {}:{:02} · Lv {}", t / 60, t % 60, lg.level)
                            })
                            .unwrap_or_default();
                        (format!("IN GAME{clock}"), PATYNA_ACCENT)
                    }
                    _ => ("DRAFT".to_string(), PATYNA_GOLD_TEXT),
                }
            } else {
                ("PRACTICE".to_string(), PATYNA_GOLD_TEXT)
            };
            let lcu_ready_while_mock = !state.is_live
                && self.config.mock_mode
                && self.lcu_status.as_ref().is_some_and(|s| s.connected);

            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .when(lcu_ready_while_mock, |el| {
                    el.child(
                        div()
                            .id("df-mast-go-live")
                            .h(px(34.0))
                            .px(px(12.0))
                            .rounded(px(6.0))
                            .bg(c(PATYNA_IMPORT_BG))
                            .border_1()
                            .border_color(c_alpha(PATYNA_ACCENT, 0.50))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(c(PATYNA_ACCENT))
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut next = this.config.clone();
                                next.mock_mode = false;
                                this.update_user_config(next, cx);
                                this.show_toast("Switched to live League Client sync", cx);
                            }))
                            .child("LCU detected · Go Live"),
                    )
                })
                .child(
                    div()
                        .h(px(34.0))
                        .px(px(13.0))
                        .rounded(px(6.0))
                        .bg(c_alpha(PATYNA_COAL, 0.86))
                        .border_1()
                        .border_color(if state.is_live && self.draft.local_action_in_progress {
                            c_alpha(PATYNA_ACCENT, 0.55)
                        } else {
                            patyna_border()
                        })
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded_full()
                                .bg(c(phase_color)),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(11.0))
                                .text_color(c(phase_color))
                                .child(phase_label),
                        ),
                )
                .into_any_element()
        };

        div()
            .h(px(mast_h.clamp(78.0, 128.0)))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(10.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(kicker),
                    )
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(if compact { 24.0 } else { 30.0 }))
                            .line_height(px(if compact { 26.0 } else { 33.0 }))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(title),
                    ),
            )
            .child(status_pill)
            .into_any_element()
    }

    fn df_render_toolbar(
        &self,
        state: &DraftRenderState,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = [
            (DraftPhaseTab::Ban, "Bans"),
            (DraftPhaseTab::Pick, "Picks"),
            (DraftPhaseTab::Build, "Builds"),
            (DraftPhaseTab::InGame, "In-game"),
        ];

        let active_tab = if state.helping_ally {
            DraftPhaseTab::Pick
        } else {
            self.draft_phase_tab
        };

        let nav = div()
            .h_full()
            .flex()
            .items_stretch()
            .gap(px(if compact { 12.0 } else { 20.0 }))
            .children(tabs.into_iter().map(|(tab, label)| {
                let active = active_tab == tab;
                div()
                    .id(SharedString::from(format!("df-phase-tab-{label}")))
                    .relative()
                    .h_full()
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(13.0))
                    .text_color(if active {
                        c(PATYNA_ACCENT)
                    } else {
                        c(PATYNA_TEXT_SECONDARY)
                    })
                    .hover(|s| s.text_color(c(PATYNA_TEXT_PRIMARY)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.draft_phase_tab = tab;
                        this.draft_scroll.set_offset(point(px(0.), px(0.)));
                        this.draft_active_role = this.draft_local_role;
                        this.draft_ally_selected_champ = None;
                        this.draft_pool_only = false;
                        this.draft_search.clear();
                        this.draft_search_input
                            .update(cx, |s, cx| s.set_value("", window, cx));
                        if matches!(tab, DraftPhaseTab::Ban | DraftPhaseTab::Pick) {
                            this.reanalyze_draft(cx);
                            this.load_draft_tier_list(cx);
                        }
                        cx.notify();
                    }))
                    .child(label)
                    .when(active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_0()
                                .right_0()
                                .h(px(2.0))
                                .bg(c(PATYNA_ACCENT)),
                        )
                    })
            }));

        let role_badge = if state.is_role_mode {
            format!(
                "{} · {}",
                mode_label(self.draft.mode),
                role_label(if state.helping_ally {
                    self.draft_active_role
                } else {
                    self.draft_local_role
                })
            )
        } else {
            mode_label(self.draft.mode).to_string()
        };

        div()
            .h(px(48.0))
            .w_full()
            .px(px(18.0))
            .bg(c(PATYNA_COAL))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(nav)
            .child(div().flex_1())
            .when(!compact, |el| {
                el.child(
                    div()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(11.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(role_badge),
                )
            })
            .when(!state.is_live, |el| {
                el.child(
                    div()
                        .id("df-tool-sample")
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(c(PATYNA_SURFACE))
                        .border_1()
                        .border_color(patyna_border())
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(11.5))
                        .text_color(c(PATYNA_TEXT_PRIMARY))
                        .hover(|s| s.bg(c(PATYNA_HOVER)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.draft = create_sample_draft(&this.catalog);
                            this.draft_local_role = Role::Mid;
                            this.draft_active_role = Role::Mid;
                            this.draft_phase_tab = DraftPhaseTab::Pick;
                            this.draft_selected_champ = None;
                            this.draft_ally_selected_champ = None;
                            this.draft_selected_ban = None;
                            this.draft_pool_only = false;
                            this.draft_build = None;
                            this.draft_local_build_champ = None;
                            this.draft_search.clear();
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.reanalyze_draft(cx);
                            this.load_draft_tier_list(cx);
                            this.show_toast("Loaded sample practice draft", cx);
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-sparkles.svg")
                                .size(px(12.5))
                                .text_color(c(PATYNA_ACCENT)),
                        )
                        .child("Sample"),
                )
                .child(
                    div()
                        .id("df-tool-reset")
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(c(PATYNA_SURFACE))
                        .border_1()
                        .border_color(patyna_border())
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(11.5))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .hover(|s| s.bg(c(PATYNA_HOVER)).text_color(c(PATYNA_TEXT_PRIMARY)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.draft = create_empty_draft(this.draft.mode);
                            this.draft_active_role = this.draft_local_role;
                            this.draft_selected_champ = None;
                            this.draft_ally_selected_champ = None;
                            this.draft_selected_ban = None;
                            this.draft_pool_only = false;
                            this.draft_build = None;
                            this.draft_local_build_champ = None;
                            this.draft_search.clear();
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.reanalyze_draft(cx);
                            this.load_draft_tier_list(cx);
                            this.show_toast("Draft cleared", cx);
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-rotate.svg")
                                .size(px(12.0))
                                .text_color(c(PATYNA_TEXT_SECONDARY)),
                        )
                        .child("Reset"),
                )
            })
            .into_any_element()
    }

    fn df_render_under_caption(&self, state: &DraftRenderState) -> AnyElement {
        let left_text = if state.helping_ally {
            "Your build edits are saved in this draft. Click your role or press Esc to return."
                .to_string()
        } else {
            match state.effective_phase {
                DraftPhaseTab::Ban => {
                    if state.is_live && self.draft.local_action_in_progress {
                        "Your turn to ban — select a target and click Hover or Ban.".to_string()
                    } else {
                        "Ban suggestions rank high-threat champions by ban rate and win rate."
                            .to_string()
                    }
                }
                DraftPhaseTab::Pick => {
                    let cname = state
                        .selected_candidate
                        .as_ref()
                        .and_then(|c| self.catalog.champions.get(&c.champion_id))
                        .map(|c| c.name.as_str())
                        .unwrap_or("selection");
                    if state.is_live && self.draft.local_action_in_progress {
                        format!(
                            "Your turn to pick — hover or lock in {cname} directly in League Client."
                        )
                    } else {
                        format!("Heuristic estimate with {cname} · pp = estimated percentage-point shift.")
                    }
                }
                DraftPhaseTab::Build => {
                    "Customize runes, summoner spells and item path, then sync all three to League Client."
                        .to_string()
                }
                DraftPhaseTab::InGame => {
                    if self.snapshot.live_game.is_some() {
                        "Live match telemetry and owned build path synced from League Live Client API."
                            .to_string()
                    } else {
                        "Draft estimate and customized setup carried over from Setup.".to_string()
                    }
                }
            }
        };

        let right_hint = if state.helping_ally {
            "Esc  Back to my role"
        } else if matches!(
            state.effective_phase,
            DraftPhaseTab::Ban | DraftPhaseTab::Pick
        ) {
            "/  Filter   ·   Esc  Clear"
        } else {
            "Click an ally role to suggest a pick"
        };

        div()
            .pt(px(10.0))
            .px(px(2.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .font_family(FONT_SANS)
            .text_size(px(11.5))
            .text_color(c(PATYNA_TEXT_MUTED))
            .child(left_text)
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(px(10.5))
                    .text_color(c(PATYNA_TEXT_MUTED))
                    .child(right_hint),
            )
            .into_any_element()
    }
}
