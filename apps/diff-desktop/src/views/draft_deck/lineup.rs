//! Pinned top 5v5 Team Lineup bar + persistent Win Probability bar (Draft V4).

use super::*;

impl DiffDesktopShell {
    pub(super) fn df_render_lineup_bar(
        &self,
        state: &DraftRenderState,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_role_mode = state.is_role_mode;
        let can_switch_ally = is_role_mode
            && matches!(
                self.draft_phase_tab,
                DraftPhaseTab::Pick | DraftPhaseTab::Build
            );

        let aligned_allies =
            map_team_to_five_roles(&self.draft.allies, &self.catalog, is_role_mode);
        let aligned_enemies =
            map_team_to_five_roles(&self.draft.enemies, &self.catalog, is_role_mode);

        let render_team = |is_enemy: bool| -> AnyElement {
            let aligned = if is_enemy {
                &aligned_enemies
            } else {
                &aligned_allies
            };
            let accent_line = if is_enemy {
                c_alpha(RED_TEAM_HEX, 0.45)
            } else {
                c_alpha(BLUE_TEAM_HEX, 0.45)
            };
            let side_key = if is_enemy { "enemy" } else { "ally" };

            let mut row = div()
                .flex_1()
                .min_w_0()
                .pt(px(5.0))
                .border_t_1()
                .border_color(accent_line)
                .flex()
                .items_center()
                .gap(px(4.0));

            for (idx, role) in ROLES_FIVE.iter().copied().enumerate() {
                let slot = aligned[idx];
                let slot_champ_id = slot.and_then(|s| s.champion_id);
                let is_completed = slot.is_some_and(|s| s.completed);
                let is_acting = slot.is_some_and(|s| s.is_acting);
                let is_hovering = slot.is_some_and(|s| s.is_hovering && !s.completed);
                let is_me = !is_enemy
                    && (slot.is_some_and(|s| s.is_local_player)
                        || (is_role_mode && !state.is_live && role == self.draft_local_role));

                let preview_id = if !is_enemy && is_role_mode && !is_completed {
                    state
                        .active_preview_champ
                        .filter(|(pr, _)| *pr == role)
                        .map(|(_, cid)| cid)
                } else {
                    None
                };
                let shown_id = if state.effective_phase == DraftPhaseTab::Ban {
                    if is_me {
                        slot_champ_id.or(self.draft_selected_champ)
                    } else {
                        slot_champ_id
                    }
                } else if is_completed {
                    slot_champ_id
                } else {
                    slot_champ_id.or(preview_id)
                };
                let champ = shown_id.and_then(|cid| self.catalog.champions.get(&cid).cloned());
                let is_active = !is_enemy
                    && can_switch_ally
                    && ((state.helping_ally && self.draft_active_role == role)
                        || (!state.helping_ally && is_me));
                let is_invite = !is_enemy && can_switch_ally && shown_id.is_none();
                let icon_sz = if compact { 28.0 } else { 34.0 };

                let base_label = if is_role_mode {
                    role_label(role).to_uppercase()
                } else if is_enemy {
                    format!("ENEMY {}", idx + 1)
                } else {
                    format!("ALLY {}", idx + 1)
                };
                let role_caption = if is_acting {
                    if is_me {
                        format!("{base_label} · TURN")
                    } else {
                        format!("{base_label} · PICKING")
                    }
                } else if is_me {
                    format!("{base_label} · YOU")
                } else if is_hovering {
                    format!("{base_label} · HOVER")
                } else {
                    base_label
                };
                let name_caption = champ.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| {
                    if is_acting {
                        "Choosing…".to_string()
                    } else if is_invite {
                        "Suggest".to_string()
                    } else {
                        "Open".to_string()
                    }
                });

                let target = if is_enemy {
                    DraftPickerTarget::EnemySlot(idx)
                } else {
                    DraftPickerTarget::AllySlot(idx)
                };
                let is_live = state.is_live;
                let clickable = (!is_enemy && can_switch_ally) || !is_live;

                let avatar: AnyElement = if let Some(ch) = champ.as_ref() {
                    let icon = game_icon(
                        &self.image_cache,
                        &self.rt,
                        Some(&ch.icon_url),
                        &ch.name,
                        icon_sz,
                        5.0,
                        if is_acting || is_active {
                            c(PATYNA_ACCENT)
                        } else {
                            white_a(0.14)
                        },
                        true,
                        true,
                    );
                    if is_hovering {
                        div().opacity(0.68).child(icon).into_any_element()
                    } else {
                        icon
                    }
                } else {
                    div()
                        .w(px(icon_sz))
                        .h(px(icon_sz))
                        .flex_shrink_0()
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(if is_acting || is_invite {
                            c_alpha(PATYNA_ACCENT, 0.55)
                        } else {
                            patyna_border()
                        })
                        .bg(c(PATYNA_SURFACE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(14.0))
                        .text_color(if is_acting || is_invite {
                            c(PATYNA_ACCENT)
                        } else {
                            c(PATYNA_TEXT_MUTED)
                        })
                        .child(if is_invite { "+" } else { "?" })
                        .into_any_element()
                };

                let slot_el = div()
                    .id(SharedString::from(format!("df-lineup-{side_key}-{idx}")))
                    .flex_1()
                    .min_w_0()
                    .px(px(if compact { 4.0 } else { 6.0 }))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .border_1()
                    .when(is_acting || is_active, |el| {
                        el.bg(c(PATYNA_SELECTED_ROW)).border_color(c_alpha(
                            PATYNA_ACCENT,
                            if is_acting { 0.80 } else { 0.55 },
                        ))
                    })
                    .when(!is_acting && !is_active && is_invite, |el| {
                        el.bg(c_alpha(PATYNA_SURFACE, 0.55))
                            .border_color(c_alpha(PATYNA_ACCENT, 0.28))
                    })
                    .when(!is_acting && !is_active && !is_invite, |el| {
                        el.border_color(c_alpha(PATYNA_BASE, 0.0))
                    })
                    .when(clickable, |el| {
                        el.cursor_pointer().hover(|s| {
                            s.bg(c(PATYNA_HOVER))
                                .border_color(c_alpha(PATYNA_ACCENT, 0.35))
                        })
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(if compact { 5.0 } else { 7.0 }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !is_enemy && can_switch_ally {
                            if role == this.draft_local_role {
                                this.draft_active_role = this.draft_local_role;
                                this.draft_ally_selected_champ = None;
                            } else {
                                this.draft_active_role = role;
                                this.draft_ally_selected_champ = None;
                            }
                            this.draft_pool_only = false;
                            this.draft_search.clear();
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.reanalyze_draft(cx);
                            this.load_draft_tier_list(cx);
                            cx.notify();
                        } else if !is_live {
                            this.open_palette(PaletteMode::DraftPick(target), window, cx);
                        }
                    }))
                    .when(!is_live, |el| {
                        el.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, _, window, cx| {
                                this.open_palette(PaletteMode::DraftPick(target), window, cx);
                            }),
                        )
                    })
                    .child(avatar)
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(9.0))
                                    .text_color(if is_acting || is_active {
                                        c(PATYNA_ACCENT)
                                    } else if is_enemy {
                                        c(RED_TEAM_HEX)
                                    } else {
                                        c(BLUE_TEAM_HEX)
                                    })
                                    .child(role_caption),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(if compact { 12.0 } else { 13.5 }))
                                    .text_color(if is_acting || is_active || is_invite {
                                        c(PATYNA_ACCENT)
                                    } else if is_hovering {
                                        c(PATYNA_TEXT_SECONDARY)
                                    } else if champ.is_some() {
                                        c(PATYNA_TEXT_PRIMARY)
                                    } else {
                                        c(PATYNA_TEXT_MUTED)
                                    })
                                    .child(name_caption),
                            ),
                    );

                row = row.child(slot_el);
            }
            row.into_any_element()
        };

        div()
            .w_full()
            .px(px(14.0))
            .py(px(9.0))
            .bg(c(PATYNA_RAISED))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(if compact { 8.0 } else { 12.0 }))
            .child(render_team(false))
            .child(
                div()
                    .flex_shrink_0()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(10.5))
                    .text_color(c(PATYNA_TEXT_MUTED))
                    .child("VS"),
            )
            .child(render_team(true))
            .into_any_element()
    }

    pub(super) fn df_render_bench_bar(
        &self,
        state: &DraftRenderState,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.draft.bench_champions.is_empty() {
            return None;
        }
        let is_live = state.is_live && self.snapshot.phase == AppPhase::ChampSelect;
        let pending = self.draft_action_pending;

        Some(
            div()
                .w_full()
                .px(px(16.0))
                .py(px(7.0))
                .bg(c(PATYNA_COAL))
                .border_b_1()
                .border_color(patyna_border())
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(10.0))
                        .text_color(c(PATYNA_TEXT_MUTED))
                        .child(if is_live {
                            "BENCH · CLICK TO SWAP"
                        } else {
                            "BENCH"
                        }),
                )
                .children(
                    self.draft
                        .bench_champions
                        .iter()
                        .copied()
                        .take(10)
                        .map(|cid| {
                            let ch = self.catalog.champions.get(&cid);
                            let cname = ch
                                .map(|c| c.name.clone())
                                .unwrap_or_else(|| format!("#{}", cid.0));
                            let icon_url = ch.map(|c| c.icon_url.as_str());
                            let tier_entry = self
                                .draft_tier_entries
                                .iter()
                                .find(|e| e.champion_id == cid);
                            let wr_badge = tier_entry
                                .map(|e| format!("{} {}", tier_label(e.tier), fmt_pct(e.win_rate)));
                            let tier_col = tier_entry
                                .map(|e| patyna_tier_hex(e.tier))
                                .unwrap_or(PATYNA_TEXT_SECONDARY);

                            div()
                                .id(("df-bench-champ", cid.0))
                                .h(px(30.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .bg(c(PATYNA_SURFACE))
                                .border_1()
                                .border_color(patyna_border())
                                .when(pending, |el| el.opacity(0.6))
                                .cursor_pointer()
                                .hover(|s| {
                                    s.bg(c(PATYNA_HOVER))
                                        .border_color(c_alpha(PATYNA_ACCENT, 0.45))
                                })
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if is_live {
                                        this.swap_draft_bench(cid, cx);
                                    } else {
                                        this.draft_selected_champ = Some(cid);
                                        this.load_draft_build(cid, cx);
                                        cx.notify();
                                    }
                                }))
                                .child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    icon_url,
                                    &cname,
                                    20.0,
                                    4.0,
                                    white_a(0.14),
                                    true,
                                    true,
                                ))
                                .child(
                                    div()
                                        .font_family(FONT_SANS)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(11.5))
                                        .text_color(c(PATYNA_TEXT_PRIMARY))
                                        .child(cname),
                                )
                                .when_some(wr_badge, |el, badge| {
                                    el.child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_size(px(10.0))
                                            .text_color(c(tier_col))
                                            .child(badge),
                                    )
                                })
                        }),
                )
                .into_any_element(),
        )
    }

    pub(super) fn df_render_win_bar(&self, state: &DraftRenderState, compact: bool) -> AnyElement {
        let is_ban = state.effective_phase == DraftPhaseTab::Ban;
        let blue_pct = state.projected_win_prob;
        let red_pct = (100.0 - blue_pct).clamp(0.0, 100.0);
        let ally_locked = self
            .draft
            .allies
            .iter()
            .filter(|s| s.champion_id.is_some())
            .count();

        let status_right: AnyElement = if is_ban {
            div()
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("Waiting for picks")
                .into_any_element()
        } else if state.effective_phase == DraftPhaseTab::InGame {
            div()
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("At lock-in")
                .into_any_element()
        } else if state.effective_phase == DraftPhaseTab::Build && !state.helping_ally {
            div()
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child(format!("Your team · {ally_locked}/5"))
                .into_any_element()
        } else {
            let sel_name = state
                .selected_candidate
                .as_ref()
                .and_then(|c| self.catalog.champions.get(&c.champion_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Current draft".to_string());
            let d = state.effective_delta;
            let delta_color = if d < -0.05 {
                c(RED_TEAM_HEX)
            } else {
                c(PATYNA_ACCENT)
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .font_family(FONT_MONO)
                .text_size(px(11.0))
                .child(div().text_color(c(PATYNA_TEXT_SECONDARY)).child(format!(
                    "{sel_name} · {} base",
                    fmt_pct(state.base_win_prob)
                )))
                .when(d.abs() >= 0.05, |el| {
                    el.child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(delta_color)
                            .child(format!("{} pp", fmt_delta(d))),
                    )
                })
                .into_any_element()
        };

        // 40-segment Patyna win-rate bar (blue vs coral)
        const SEGMENTS: usize = 40;
        let blue_segs = if is_ban {
            0
        } else {
            ((blue_pct / 100.0) * SEGMENTS as f32).round() as usize
        };

        div()
            .h(px(48.0))
            .w_full()
            .px(px(18.0))
            .bg(c(PATYNA_SURFACE))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(if compact { 10.0 } else { 16.0 }))
            .child(
                div()
                    .w(px(if compact { 52.0 } else { 64.0 }))
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(if compact { 17.0 } else { 21.0 }))
                    .text_color(c(BLUE_TEAM_HEX))
                    .child(if is_ban {
                        "—".to_string()
                    } else {
                        fmt_pct(blue_pct)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(10.0))
                                    .text_color(c(PATYNA_TEXT_MUTED))
                                    .child("DRAFT ESTIMATE"),
                            )
                            .child(status_right),
                    )
                    .child(
                        div()
                            .h(px(6.0))
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .children((0..SEGMENTS).map(|i| {
                                let bg = if is_ban {
                                    c(PATYNA_HOVER)
                                } else if i < blue_segs {
                                    c(BLUE_TEAM_HEX)
                                } else {
                                    c(RED_TEAM_HEX)
                                };
                                div().flex_1().h_full().rounded(px(1.0)).bg(bg)
                            })),
                    ),
            )
            .child(
                div()
                    .w(px(if compact { 52.0 } else { 64.0 }))
                    .flex()
                    .justify_end()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(if compact { 17.0 } else { 21.0 }))
                    .text_color(c(RED_TEAM_HEX))
                    .child(if is_ban {
                        "—".to_string()
                    } else {
                        fmt_pct(red_pct)
                    }),
            )
            .into_any_element()
    }
}
