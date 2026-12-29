//! Bans & Picks view (and Ally Pick Suggestions) — Hero splash card + Blitz-style candidate cards.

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
        let hero_champ_id = selected
            .map(|c| c.champion_id)
            .unwrap_or(state.local_champ_id);
        let hero_champ = self.catalog.champions.get(&hero_champ_id).cloned();
        let hero_name = hero_champ
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("Champion #{}", hero_champ_id.0));
        let hero_splash = hero_champ.as_ref().and_then(|ch| {
            let url = splash_url(&ch.key);
            match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
                ImageLookup::Ready(im) => Some(im),
                _ => None,
            }
        });

        let kicker = if for_ban {
            "SUGGESTED BAN".to_string()
        } else if state.helping_ally {
            if let Some(enemy) = &state.enemy_lane_champ {
                format!(
                    "{} SUGGESTION  /  VS {}",
                    role_label(self.draft_active_role).to_uppercase(),
                    enemy.name.to_uppercase()
                )
            } else {
                format!(
                    "{} SUGGESTION",
                    role_label(self.draft_active_role).to_uppercase()
                )
            }
        } else {
            let is_top = state
                .candidates
                .first()
                .is_some_and(|c| c.champion_id == hero_champ_id);
            let lead = if is_top {
                "★ BEST FIT"
            } else {
                "PICK PREVIEW"
            };
            if let Some(enemy) = &state.enemy_lane_champ {
                format!("{lead}  /  VS {}", enemy.name.to_uppercase())
            } else {
                lead.to_string()
            }
        };

        let in_pool = selected.is_some_and(|c| c.in_pool);
        let reason_text = selected.map(|c| c.reason.clone()).unwrap_or_else(|| {
            if for_ban {
                "Select a ban target to inspect threat metrics.".to_string()
            } else {
                "Select a champion card to preview its impact on the draft.".to_string()
            }
        });

        let hero_stat_pill: Option<AnyElement> = selected.map(|cand| {
            if for_ban {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .font_family(FONT_MONO)
                    .text_size(px(11.5))
                    .child(
                        div()
                            .text_color(c(PATYNA_GOLD_TEXT))
                            .child(format!("{} ban", fmt_pct(cand.ban_rate))),
                    )
                    .child(
                        div()
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(format!("{} WR", fmt_pct(cand.win_rate))),
                    )
                    .into_any_element()
            } else {
                let d = cand.delta;
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .font_family(FONT_MONO)
                    .text_size(px(11.5))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(if d < 0.0 {
                                c(RED_TEAM_HEX)
                            } else {
                                c(PATYNA_ACCENT)
                            })
                            .child(format!("{} pp", fmt_delta(d))),
                    )
                    .child(
                        div()
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(format!("{} WR", fmt_pct(cand.win_rate))),
                    )
                    .into_any_element()
            }
        });

        // ── Left Hero Splash Card ──
        let hero_card = div()
            .relative()
            .overflow_hidden()
            .bg(c(PATYNA_RAISED))
            .when(!compact, |el| {
                el.w(relative(0.32))
                    .min_w(px(260.0))
                    .min_h(px(330.0))
                    .border_r_1()
                    .border_color(patyna_border())
            })
            .when(compact, |el| {
                el.w_full()
                    .min_h(px(172.0))
                    .border_b_1()
                    .border_color(patyna_border())
            })
            .flex()
            .flex_col()
            .justify_end()
            .p(px(20.0))
            .when_some(hero_splash, |el, im| {
                el.child(
                    img(im)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
            })
            // Dark Patyna vertical vignette for high-contrast text over splash
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(c_alpha(PATYNA_COAL, 0.14), 0.0),
                linear_color_stop(c_alpha(PATYNA_COAL, 0.96), 0.88),
            )))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(10.0))
                            .text_color(c(PATYNA_ACCENT))
                            .child(kicker),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(if compact { 26.0 } else { 30.0 }))
                                    .line_height(px(32.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY))
                                    .child(hero_name),
                            )
                            .when(!for_ban && in_pool, |el| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(c_alpha(PATYNA_GOLD_TEXT, 0.18))
                                        .border_1()
                                        .border_color(c_alpha(PATYNA_GOLD_TEXT, 0.35))
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(10.0))
                                        .text_color(c(PATYNA_GOLD_TEXT))
                                        .child("★ Pool"),
                                )
                            }),
                    )
                    .when_some(hero_stat_pill, |el, pill| el.child(pill))
                    .child(
                        div()
                            .mt(px(2.0))
                            .font_family(FONT_SANS)
                            .text_size(px(12.5))
                            .line_height(px(19.0))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(reason_text),
                    ),
            );

        // ── Right Section: Filter bar + 4-col Blitz-style Cards Grid ──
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
        let cols: usize = if compact { 2 } else { 4 };
        let card_h = if wide { 126.0 } else { 112.0 };
        let shown_candidates = &state.candidates[..state.candidates.len().min(8)];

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
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        }))
                        .child("Clear filters"),
                )
                .into_any_element()
        } else {
            let mut grid = div()
                .px(px(16.0))
                .pb(px(16.0))
                .flex()
                .flex_col()
                .gap(px(8.0));

            for chunk in shown_candidates.chunks(cols) {
                let mut row = div().flex().items_stretch().gap(px(8.0));
                for cand in chunk {
                    let cid = cand.champion_id;
                    let is_sel = hero_champ_id == cid;
                    let ch = self.catalog.champions.get(&cid);
                    let cname = ch
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| format!("#{}", cid.0));
                    let art = ch.and_then(|c| {
                        let url = splash_url(&c.key);
                        match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
                            ImageLookup::Ready(im) => Some(im),
                            _ => None,
                        }
                    });
                    let tier_str = tier_label(cand.tier);
                    let tier_col = patyna_tier_hex(cand.tier);
                    let metric_text = if for_ban {
                        format!("{} ban", fmt_pct(cand.ban_rate))
                    } else {
                        format!("{} pp", fmt_delta(cand.delta))
                    };
                    let metric_col = if for_ban {
                        c(PATYNA_GOLD_TEXT)
                    } else if cand.delta < 0.0 {
                        c(RED_TEAM_HEX)
                    } else {
                        c(PATYNA_ACCENT)
                    };
                    let helping_ally = state.helping_ally;

                    row = row.child(
                        div()
                            .id(("df-cand-card", cid.0))
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h(px(card_h))
                            .rounded(px(8.0))
                            .overflow_hidden()
                            .bg(c(PATYNA_SURFACE))
                            .border_1()
                            .border_color(if is_sel {
                                c(PATYNA_ACCENT)
                            } else {
                                white_a(0.14)
                            })
                            .cursor_pointer()
                            .hover(|s| s.border_color(c_alpha(PATYNA_ACCENT, 0.72)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if for_ban {
                                    this.draft_selected_ban = Some(cid);
                                } else if helping_ally {
                                    this.draft_ally_selected_champ = Some(cid);
                                } else {
                                    this.draft_selected_champ = Some(cid);
                                    this.draft_sheet_synced = false;
                                }
                                cx.notify();
                            }))
                            .when_some(art, |el, im| {
                                el.child(
                                    img(im)
                                        .absolute()
                                        .inset_0()
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                )
                            })
                            // Bottom dark gradient overlay for legibility
                            .child(div().absolute().inset_0().bg(linear_gradient(
                                180.0,
                                linear_color_stop(c_alpha(PATYNA_COAL, 0.08), 0.25),
                                linear_color_stop(c_alpha(PATYNA_COAL, 0.94), 1.0),
                            )))
                            // Top-left Tier badge
                            .child(
                                div()
                                    .absolute()
                                    .top(px(6.0))
                                    .left(px(6.0))
                                    .px(px(6.0))
                                    .py(px(1.0))
                                    .rounded(px(5.0))
                                    .bg(c_alpha(PATYNA_COAL, 0.88))
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(13.5))
                                    .text_color(c(tier_col))
                                    .child(tier_str),
                            )
                            // Top-right Checkmark when selected
                            .when(is_sel, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top(px(6.0))
                                        .right(px(6.0))
                                        .w(px(20.0))
                                        .h(px(20.0))
                                        .rounded_full()
                                        .bg(c(PATYNA_ACCENT))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_size(px(11.0))
                                        .text_color(c(PATYNA_COAL))
                                        .child("✓"),
                                )
                            })
                            // Bottom champion name + pp / ban rate
                            .child(
                                div()
                                    .absolute()
                                    .left(px(9.0))
                                    .right(px(9.0))
                                    .bottom(px(7.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(14.0))
                                            .text_color(c(PATYNA_TEXT_PRIMARY))
                                            .child(cname),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(11.0))
                                            .text_color(metric_col)
                                            .child(metric_text),
                                    ),
                            ),
                    );
                }
                // Fill trailing columns so cards maintain uniform width
                for _ in chunk.len()..cols {
                    row = row.child(div().flex_1().min_w_0());
                }
                grid = grid.child(row);
            }
            grid.into_any_element()
        };

        let right_col = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(sub_header)
            .child(cards_area);

        div()
            .w_full()
            .flex()
            .when(compact, |el| el.flex_col())
            .when(!compact, |el| el.items_stretch())
            .child(hero_card)
            .child(right_col)
            .into_any_element()
    }
}
