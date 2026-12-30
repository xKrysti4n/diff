use super::*;

impl DiffDesktopShell {
    pub(super) fn df_render_ban_pick_body(
        &self,
        state: &DraftRenderState,
        compact: bool,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let for_ban = state.effective_phase == DraftPhaseTab::Ban;
        let selected = state.selected_candidate.as_ref();
        let section_title = if for_ban {
            "Ban targets".to_string()
        } else if state.helping_ally {
            format!("{} picks", role_label(self.draft_active_role))
        } else {
            "Suggested picks".to_string()
        };

        let has_search = !self.draft_search.is_empty();
        let search_box = div()
            .h(px(32.0))
            .w(px(if compact { 150.0 } else { 196.0 }))
            .px(px(9.0))
            .rounded(px(6.0))
            .bg(c(PATYNA_SURFACE))
            .border_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                svg()
                    .path("diff/icon-search.svg")
                    .size(px(13.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.draft_search_input)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .h(px(24.0)),
                ),
            )
            .when(has_search, |el| {
                el.child(
                    div()
                        .id("df-search-clear-btn")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.draft_search.clear();
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-x.svg")
                                .size(px(12.0))
                                .text_color(c(PATYNA_TEXT_SECONDARY)),
                        ),
                )
            });

        let pool_active = self.draft_pool_only;
        let sub_header = div()
            .px(px(16.0))
            .py(px(12.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(16.5))
                    .text_color(c(PATYNA_TEXT_PRIMARY))
                    .child(section_title),
            )
            .when(!for_ban, |e| {
                e.children(
                    [
                        (DraftSort::Fit, "Best fit"),
                        (DraftSort::Meta, "Meta"),
                        (DraftSort::Counter, "Counters"),
                    ]
                    .into_iter()
                    .filter(|(sort, _)| {
                        *sort != DraftSort::Counter || !self.draft_matchups.is_empty()
                    })
                    .map(|(sort, label)| {
                        div()
                            .id(label)
                            .px(px(8.))
                            .py(px(6.))
                            .cursor_pointer()
                            .rounded(px(5.))
                            .text_size(px(12.))
                            .text_color(c(if self.draft_sort == sort {
                                PATYNA_ACCENT
                            } else {
                                PATYNA_TEXT_SECONDARY
                            }))
                            .when(self.draft_sort == sort, |e| e.bg(c(PATYNA_SELECTED_ROW)))
                            .hover(|e| e.bg(c(PATYNA_HOVER)))
                            .child(label)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_sort = sort;
                                cx.notify()
                            }))
                    }),
                )
            })
            .child(div().flex_1())
            .child(search_box)
            .when(!for_ban, |el| {
                el.child(
                    div()
                        .id("df-pool-toggle")
                        .h(px(32.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .border_1()
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(12.0))
                        .when(pool_active, |e| {
                            e.bg(c(PATYNA_SELECTED_ROW))
                                .border_color(c_alpha(PATYNA_ACCENT, 0.45))
                                .text_color(c(PATYNA_ACCENT))
                        })
                        .when(!pool_active, |e| {
                            e.bg(c(PATYNA_SURFACE))
                                .border_color(patyna_border())
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .hover(|s| s.bg(c(PATYNA_HOVER)).text_color(c(PATYNA_TEXT_PRIMARY)))
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.draft_pool_only = !this.draft_pool_only;
                            cx.notify();
                        }))
                        .child("★ My pool"),
                )
            });

        // Cards grid (4 columns on desktop, 2 on compact)
        let shown_candidates = &state.candidates;
        let cards_area: AnyElement = if shown_candidates.is_empty() {
            div()
                .px(px(16.0))
                .py(px(36.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .text_size(px(13.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("No matching champions in this draft.")
                .child(
                    div()
                        .id("df-clear-filters")
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(5.0))
                        .bg(c(PATYNA_SURFACE))
                        .border_1()
                        .border_color(patyna_border())
                        .cursor_pointer()
                        .text_color(c(PATYNA_ACCENT))
                        .hover(|s| s.bg(c(PATYNA_HOVER)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.draft_search.clear();
                            this.draft_pool_only = false;
                            this.draft_sort = DraftSort::Fit;
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        }))
                        .child("Clear filters"),
                )
                .into_any_element()
        } else {
            let helping_ally = state.helping_ally;
            let projections = state
                .view_draft
                .allies
                .iter()
                .any(|s| s.completed && s.champion_id.is_some())
                && state
                    .view_draft
                    .enemies
                    .iter()
                    .any(|s| s.completed && s.champion_id.is_some())
                && state.active_preview_champ.is_some();
            let counter = !for_ban && self.draft_sort == DraftSort::Counter;
            let metric = |value: String, tint| {
                div()
                    .w(px(if compact { 86. } else { 112. }))
                    .text_right()
                    .font_family(FONT_MONO)
                    .text_color(c(tint))
                    .child(value)
            };
            let headings = div()
                .gap(px(8.))
                .flex()
                .items_center()
                .px(px(15.))
                .h(px(32.))
                .bg(c(PATYNA_SURFACE))
                .text_size(px(11.))
                .child(div().flex_1().child("CHAMPION"))
                .child(metric(
                    if counter { "VS WR" } else { "TIER" }.into(),
                    PATYNA_TEXT_SECONDARY,
                ))
                .child(metric("WIN RATE".into(), PATYNA_TEXT_SECONDARY))
                .when(!for_ban, |e| {
                    e.child(metric(
                        if projections { "WITH PICK" } else { "GAMES" }.into(),
                        PATYNA_TEXT_SECONDARY,
                    ))
                })
                .child(metric(
                    if for_ban {
                        "BAN RATE"
                    } else if projections {
                        "IMPACT"
                    } else {
                        "PICK RATE"
                    }
                    .into(),
                    PATYNA_TEXT_SECONDARY,
                ));
            div()
                .flex()
                .flex_col()
                .child(headings)
                .children(shown_candidates.iter().enumerate().map(|(index, cand)| {
                    let cid = cand.champion_id;
                    let projected = state
                        .view_draft
                        .recommendations
                        .iter()
                        .find(|r| r.champion_id == cid)
                        .filter(|_| projections);
                    let tier_entry = self
                        .draft_tier_entries
                        .iter()
                        .find(|e| e.champion_id == cid);
                    let active = selected.is_some_and(|s| s.champion_id == cid);
                    let name = self.catalog.champion_name(cid);
                    let icon = self
                        .catalog
                        .champions
                        .get(&cid)
                        .map(|c| c.icon_url.as_str());
                    let tint = if for_ban {
                        PATYNA_GOLD_TEXT
                    } else if cand.delta < 0. {
                        RED_TEAM_HEX
                    } else {
                        PATYNA_ACCENT
                    };
                    div()
                        .id(("draft-candidate", cid.0 as usize))
                        .flex()
                        .items_center()
                        .px(px(14.))
                        .gap(px(8.))
                        .h(px(if wide { 62. } else { 54. }))
                        .flex_shrink_0()
                        .cursor_pointer()
                        .border_b_1()
                        .border_color(white_a(0.06))
                        .when(active, |e| {
                            e.bg(linear_gradient(
                                90.,
                                linear_color_stop(c(PATYNA_SELECTED_ROW), 0.),
                                linear_color_stop(c(PATYNA_RAISED), 1.),
                            ))
                        })
                        .hover(|e| e.bg(c(PATYNA_HOVER)))
                        .text_size(px(13.))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_color(c(if index == 0 {
                                    PATYNA_GOLD_TEXT
                                } else {
                                    PATYNA_TEXT_MUTED
                                }))
                                .child(format!("{:02}", index + 1)),
                        )
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            icon,
                            &name,
                            38.,
                            6.,
                            patyna_border(),
                            true,
                            true,
                        ))
                        .child(div().text_color(c(PATYNA_TEXT_PRIMARY)).child(name))
                        .when(cand.in_pool, |e| {
                            e.child(div().text_color(c(PATYNA_GOLD_TEXT)).child("\u{2605}"))
                        })
                        .child(div().flex_1())
                        .when(!for_ban && projections, |e| {
                            e.child(
                                div()
                                    .w(relative(0.16))
                                    .h(px(6.))
                                    .rounded(px(3.))
                                    .bg(c(PATYNA_SURFACE))
                                    .child(
                                        div()
                                            .h_full()
                                            .rounded(px(3.))
                                            .bg(c(tint))
                                            .w(relative((cand.delta.abs() / 5.).min(1.))),
                                    ),
                            )
                        })
                        .child(if counter {
                            metric(
                                self.draft_matchups
                                    .iter()
                                    .find(|m| m.opponent_id == cid)
                                    .map(|m| fmt_pct(100. - m.win_rate))
                                    .unwrap_or_default(),
                                PATYNA_ACCENT,
                            )
                        } else {
                            metric(tier_label(cand.tier).into(), patyna_tier_hex(cand.tier))
                        })
                        .child(metric(fmt_pct(cand.win_rate), PATYNA_TEXT_PRIMARY))
                        .when(!for_ban, |e| {
                            e.child(metric(
                                if projections {
                                    projected.map(|r| fmt_pct(r.predicted_win_rate))
                                } else {
                                    tier_entry.map(|e| crate::data::fmt_int(e.matches))
                                }
                                .unwrap_or_else(|| "-".into()),
                                tint,
                            ))
                        })
                        .child(metric(
                            if for_ban {
                                fmt_pct(cand.ban_rate)
                            } else if !projections {
                                tier_entry
                                    .map(|e| fmt_pct(e.pick_rate))
                                    .unwrap_or_else(|| "-".into())
                            } else if projected.is_some() {
                                format!("{:+.1} pp", cand.delta)
                            } else {
                                "-".into()
                            },
                            tint,
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if for_ban {
                                this.draft_selected_ban = Some(cid)
                            } else if helping_ally {
                                this.draft_ally_selected_champ = Some(cid)
                            } else {
                                this.draft_selected_champ = Some(cid);
                                this.draft_sheet_synced = false;
                            }
                            cx.notify();
                        }))
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .bg(c(PATYNA_RAISED))
            .child(sub_header)
            .child(cards_area)
            .into_any_element()
    }
}
