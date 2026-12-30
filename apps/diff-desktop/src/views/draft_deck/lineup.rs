//! Pinned top 5v5 Team Lineup bar + persistent Win Probability bar (Draft V4).

use super::*;

impl DiffDesktopShell {
    pub(super) fn df_render_team(
        &self,
        state: &DraftRenderState,
        compact: bool,
        is_enemy: bool,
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
            .flex()
            .flex_col()
            .w(px(if compact { 88. } else { 154. }))
            .flex_shrink_0()
            .h_full()
            .bg(c(PATYNA_RAISED))
            .rounded(px(9.))
            .overflow_hidden()
            .border_1()
            .border_color(accent_line);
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
            let icon_sz = if compact { 23.0 } else { 42.0 };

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
                .min_h_0()
                .overflow_hidden()
                .when(compact, |e| e.flex_col())
                .when(!compact && is_enemy, |e| e.flex_row_reverse())
                .bg(linear_gradient(
                    if is_enemy { 270. } else { 90. },
                    linear_color_stop(
                        c_alpha(
                            if is_enemy {
                                RED_TEAM_HEX
                            } else {
                                BLUE_TEAM_HEX
                            },
                            0.09,
                        ),
                        0.,
                    ),
                    linear_color_stop(
                        c_alpha(
                            if is_enemy {
                                RED_TEAM_HEX
                            } else {
                                BLUE_TEAM_HEX
                            },
                            0.,
                        ),
                        1.,
                    ),
                ))
                .rounded(px(6.0))
                .border_1()
                .when(is_acting || is_active, |el| {
                    el.bg(c(PATYNA_SELECTED_ROW))
                        .border_color(c_alpha(PATYNA_ACCENT, if is_acting { 0.80 } else { 0.55 }))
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
                .gap(px(if compact { 1.0 } else { 7.0 }))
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
                        .when(!compact, |e| e.flex_1())
                        .when(compact, |e| e.items_center())
                        .when(is_enemy && !compact, |e| e.items_end())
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
                                .child(if compact && is_me {
                                    "YOU".to_string()
                                } else {
                                    role_caption
                                }),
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
        let bans = if is_enemy {
            &self.draft.enemy_bans
        } else {
            &self.draft.ally_bans
        };
        row.when(!bans.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .h(px(30.))
                    .flex_shrink_0()
                    .children(
                        bans.iter()
                            .take(5)
                            .filter_map(|id| self.catalog.champions.get(id))
                            .map(|ch| {
                                game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    Some(&ch.icon_url),
                                    &ch.name,
                                    if compact { 14. } else { 23. },
                                    4.,
                                    patyna_border(),
                                    true,
                                    true,
                                )
                            }),
                    ),
            )
        })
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
        let sides = [&self.draft.allies, &self.draft.enemies].map(|slots| {
            slots
                .iter()
                .filter(|s| s.completed)
                .filter_map(|s| s.champion_id)
                .collect::<Vec<_>>()
        });
        let known =
            sides.iter().all(|ids| !ids.is_empty()) && state.view_draft.win_probability.is_some();
        let side = |idx: usize| {
            let ids = &sides[idx];
            let tint = if idx == 0 {
                BLUE_TEAM_HEX
            } else {
                RED_TEAM_HEX
            };
            let mut panel = div().flex().flex_col().flex_1().gap(px(3.));
            let score = if idx == 0 {
                state.base_win_prob
            } else {
                100. - state.base_win_prob
            };
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(c(tint))
                    .child(format!(
                        "{}  {}/5",
                        if idx == 0 { "Allies" } else { "Enemies" },
                        ids.len()
                    ))
                    .child(div().flex_1())
                    .when(known, |e| {
                        e.child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(23.))
                                .child(fmt_pct(score)),
                        )
                    }),
            );
            if ids.is_empty() {
                return panel.child("Waiting for picks");
            }
            let d = diff_core::damage_for_champions(
                ids.iter().filter_map(|id| self.catalog.champions.get(id)),
            );
            let parts = [
                ("AD", d.physical_pct, RED_TEAM_HEX),
                ("AP", d.magic_pct, 0xadb5ff),
                ("True", d.true_pct, PATYNA_TEXT_PRIMARY),
            ];
            panel
                .child(
                    div()
                        .flex()
                        .h(px(5.))
                        .rounded(px(2.))
                        .overflow_hidden()
                        .children(
                            parts
                                .map(|(_, pct, t)| div().w(relative(pct / 100.)).h_full().bg(c(t))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .font_family(FONT_MONO)
                        .text_size(px(11.))
                        .children(parts.map(|(label, pct, t)| {
                            div().text_color(c(t)).child(format!("{pct:.0}% {label}"))
                        })),
                )
        };
        let count = sides[0].len() + sides[1].len();
        let label = if !known {
            "Waiting for both teams".into()
        } else if state.effective_phase == DraftPhaseTab::InGame {
            "Pre-game estimate".into()
        } else if state.effective_delta.abs() > 0.05 {
            format!(
                "Preview {} ({:+.1} pp)",
                fmt_pct(state.projected_win_prob),
                state.effective_delta
            )
        } else {
            format!("{count}/10 locked")
        };
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(20.))
            .px(px(18.))
            .py(px(7.))
            .bg(c(PATYNA_RAISED))
            .text_size(px(12.))
            .text_color(c(PATYNA_TEXT_SECONDARY))
            .child(side(0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .w(px(if compact { 210. } else { 260. }))
                    .gap(px(4.))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .text_size(px(17.))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child("Draft win estimate"),
                    )
                    .child(label)
                    .child(div().flex().gap(px(3.)).children((0..10).map(|i| {
                        div().w(px(13.)).h(px(3.)).bg(if i < count {
                            c(PATYNA_ACCENT)
                        } else {
                            patyna_frame()
                        })
                    }))),
            )
            .child(side(1))
            .into_any_element()
    }
}
