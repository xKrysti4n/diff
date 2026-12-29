use gpui::{Context, Focusable, KeyDownEvent, KeyUpEvent, Window};

use crate::data::EscapeAction;
use crate::models::{ActiveDialog, AppTab, ChampionTab, PaletteMode, build_palette_items};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    fn is_any_text_input_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        [
            &self.tl_search_input,
            &self.champ_matchup_input,
            &self.champ_opponent_input,
            &self.draft_search_input,
            &self.augments_search_input,
            &self.settings_fixture_input,
            &self.settings_meta_url_input,
            &self.settings_webhook_input,
            &self.palette_input,
            &self.feedback_author_input,
            &self.feedback_msg_input,
        ]
        .iter()
        .any(|inp| inp.read(cx).focus_handle(cx).is_focused(window))
    }

    pub(super) fn handle_key_up(
        &mut self,
        event: &KeyUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key.as_str() == "space" && self.champ_compare_space_held {
            self.champ_compare_space_held = false;
            self.champ_comparing_original = false;
            cx.notify();
        }
    }

    pub(super) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = &event.keystroke.modifiers;

        // Global Ctrl/Cmd + K toggles Command Palette
        if (mods.control || mods.platform) && key.eq_ignore_ascii_case("k") {
            if self.palette_mode == Some(PaletteMode::Find) {
                self.close_palette(window, cx);
            } else {
                self.open_palette(PaletteMode::Find, window, cx);
            }
            cx.stop_propagation();
            return;
        }

        // Command Palette keyboard navigation (Up / Down / Enter / Escape)
        if let Some(pmode) = self.palette_mode {
            let items = build_palette_items(
                &self.catalog,
                pmode,
                &self.config.favorite_champions,
                &self.palette_query,
            );
            match key {
                "escape" => {
                    self.close_palette(window, cx);
                    cx.stop_propagation();
                    return;
                }
                "down" if !items.is_empty() => {
                    self.palette_active_idx = (self.palette_active_idx + 1) % items.len();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "up" if !items.is_empty() => {
                    self.palette_active_idx =
                        (self.palette_active_idx + items.len() - 1) % items.len();
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                "enter" => {
                    self.confirm_palette_selection(window, cx);
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            }
        }

        // Close open modal dialog on Escape
        if key == "escape" && self.active_dialog.is_some() {
            self.active_dialog = None;
            window.focus(&self.root_focus, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let cur_tab = self.nav.current().tab;
        let tl_search_focused = self
            .tl_search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);

        // Tier List specific Escape / `/` / Enter behavior (Stage 1 contract)
        if cur_tab == AppTab::Draft && self.active_dialog.is_none() {
            let draft_search_focused = self
                .draft_search_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window);
            if key == "escape" {
                if !self.draft_search.is_empty() {
                    self.draft_search.clear();
                    self.draft_search_input
                        .update(cx, |s, cx| s.set_value("", window, cx));
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if draft_search_focused {
                    window.focus(&self.root_focus, cx);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if self.draft_active_role != self.draft_local_role {
                    self.draft_active_role = self.draft_local_role;
                    self.draft_ally_selected_champ = None;
                    self.draft_pool_only = false;
                    self.reanalyze_draft(cx);
                    self.load_draft_tier_list(cx);
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
            }
            if key == "/" && !mods.control && !mods.platform && !mods.alt && !draft_search_focused {
                self.draft_search_input
                    .update(cx, |s, cx| s.focus(window, cx));
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }

        if cur_tab == AppTab::TierList && self.active_dialog.is_none() {
            if key == "escape" {
                let action = self
                    .tl_model
                    .handle_escape(tl_search_focused, &self.catalog);
                match action {
                    EscapeAction::ClosedMenu => {
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::ClearedSearch => {
                        self.tl_search_input
                            .update(cx, |s, cx| s.set_value("", window, cx));
                        self.reset_tl_scroll();
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::BlurSearch => {
                        window.focus(&self.root_focus, cx);
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    EscapeAction::Nothing => {}
                }
            }
            if key == "/" && !mods.control && !mods.platform && !mods.alt && !tl_search_focused {
                self.tl_model.open_menu = None;
                self.tl_search_input.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if key == "enter"
                && tl_search_focused
                && !self.tl_model.rows.is_empty()
                && let Some(evt) = self.tl_model.select_first_result()
            {
                self.open_champion_from_tierlist(evt, cx);
                cx.stop_propagation();
                return;
            }
        }

        // Builds view Escape behavior (closes popovers, menus, skill popup, or exits compare)
        if cur_tab == AppTab::Champion && key == "escape" {
            let mut handled = false;
            if self.champ_opponent_menu_open {
                self.champ_opponent_menu_open = false;
                window.focus(&self.root_focus, cx);
                handled = true;
            }
            if self.champ_rank_menu_open {
                self.champ_rank_menu_open = false;
                handled = true;
            }
            if self.champ_mode_menu_open {
                self.champ_mode_menu_open = false;
                handled = true;
            }
            if self.champ_skill_popup_pinned || self.champ_skill_popup_hovered {
                self.champ_skill_popup_pinned = false;
                self.champ_skill_popup_hovered = false;
                handled = true;
            }
            if self.champ_comparing_original || self.champ_compare_space_held {
                self.champ_comparing_original = false;
                self.champ_compare_space_held = false;
                handled = true;
            }
            if handled {
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }

        if key == "escape" && self.champ_mode_menu_open {
            self.champ_mode_menu_open = false;
            cx.stop_propagation();
            cx.notify();
            return;
        }

        let any_input = self.is_any_text_input_focused(window, cx);
        if any_input || self.active_dialog.is_some() {
            return;
        }

        // Builds view non-editing shortcuts (`Ctrl+Z/Y`, `Space`, `/`, `1/2/3`, `D`)
        if cur_tab == AppTab::Champion {
            if (mods.control || mods.platform) && !mods.alt {
                if key.eq_ignore_ascii_case("z") {
                    if mods.shift {
                        self.champ_redo(cx);
                    } else {
                        self.champ_undo(cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                if key.eq_ignore_ascii_case("y") {
                    self.champ_redo(cx);
                    cx.stop_propagation();
                    return;
                }
            }
            if key == "space" && !mods.control && !mods.platform && !mods.alt {
                if self.champ_diff_count() > 0 && !self.champ_compare_space_held {
                    self.champ_compare_space_held = true;
                    self.champ_comparing_original = true;
                    self.champ_rank_menu_open = false;
                    self.champ_opponent_menu_open = false;
                    self.champ_skill_popup_pinned = false;
                    self.champ_skill_popup_hovered = false;
                    cx.notify();
                }
                cx.stop_propagation();
                return;
            }
            if !self.champ_comparing_original && !mods.control && !mods.platform && !mods.alt {
                if key == "/" && !mods.shift && self.mode == diff_types::GameMode::RankedSolo {
                    self.open_opponent_menu(window, cx);
                    cx.stop_propagation();
                    return;
                }
                if matches!(key, "1" | "2" | "3") {
                    let idx = match key {
                        "1" => 0,
                        "2" => 1,
                        _ => 2,
                    };
                    self.select_build_variant(idx, cx);
                    cx.stop_propagation();
                    return;
                }
                if key.eq_ignore_ascii_case("d") && self.champ_tab == ChampionTab::Overview {
                    self.champ_swap_spells_df = !self.champ_swap_spells_df;
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
            }
        }

        // Global non-editing shortcuts: `?`, `Alt+Left/Right`, `Alt+1..4`
        if key == "?" || (mods.shift && key == "/") {
            self.active_dialog = Some(ActiveDialog::Shortcuts);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if mods.alt && key == "left" {
            if self.nav.back() {
                let cur = self.nav.current();
                if cur.tab == AppTab::Champion {
                    self.load_champion_build(cur.champion_id, self.mode, cur.role, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if mods.alt && key == "right" {
            if self.nav.forward() {
                let cur = self.nav.current();
                if cur.tab == AppTab::Champion {
                    self.load_champion_build(cur.champion_id, self.mode, cur.role, cx);
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if mods.alt {
            let target = match key {
                "1" => Some(AppTab::TierList),
                "2" => Some(AppTab::Champion),
                "3" => Some(AppTab::Draft),
                "4" => Some(AppTab::Augments),
                _ => None,
            };
            if let Some(tab) = target {
                self.navigate(tab, None, None, cx);
                cx.stop_propagation();
            }
        }
    }
}
