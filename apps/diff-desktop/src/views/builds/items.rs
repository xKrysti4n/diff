use super::*;

impl DiffDesktopShell {
    pub(crate) fn bv_render_items_tab(
        &self,
        build: &ChampionBuild,
        compact: bool,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shop = build_item_shop_view(build, &self.champ_custom_route);
        let has_any_custom = self.champ_custom_route.iter().any(Option::is_some);
        let hits_count = shop.matching_sets.len();
        let listing_open = self.champ_sets_list_open;

        // ── Top "Your path" bar (.trail) ──
        let mut slot_boxes = div().flex().items_center().gap(px(6.0));
        for (i, badge) in BUILD_SLOT_BADGES.iter().enumerate() {
            let chosen = self.champ_custom_route[i];
            let ghost = self
                .champ_preview_slot
                .filter(|(col, _)| *col == i)
                .map(|(_, id)| id);
            let display_id = ghost.or(chosen);
            let is_ghost = ghost.is_some() && ghost != chosen;

            slot_boxes = slot_boxes.child(
                div()
                    .id(("bv-slot-box", i))
                    .w(px(36.0))
                    .h(px(36.0))
                    .rounded(px(5.0))
                    .bg(if is_ghost {
                        c(PATYNA_HOVER)
                    } else {
                        c(PATYNA_SURFACE)
                    })
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                    .cursor_pointer()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_size(px(12.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.champ_custom_route[i].is_some() {
                            this.champ_push_undo();
                            this.champ_custom_route[i] = None;
                            this.champ_synced_runes = false;
                            this.champ_imported_build = false;
                            this.draft_sheet_synced = false;
                            cx.notify();
                        }
                    }))
                    .when_some(display_id, |el, id| {
                        el.child(
                            div()
                                .opacity(if is_ghost { 0.68 } else { 1.0 })
                                .child(self.bv_item_icon(id, 36.0, 5.0, false)),
                        )
                    })
                    .when(display_id.is_none(), |el| el.child(*badge)),
            );
        }

        let trail_bar = div()
            .px(px(16.0))
            .py(px(13.0))
            .bg(c(PATYNA_RAISED))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .mr(px(4.0))
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(14.0))
                    .text_color(c(PATYNA_TEXT_PRIMARY))
                    .child("Your path"),
            )
            .child(slot_boxes)
            .child(
                div()
                    .id("bv-items-reset")
                    .ml(px(4.0))
                    .h(px(34.0))
                    .px(px(11.0))
                    .rounded(px(5.0))
                    .bg(c(PATYNA_SURFACE))
                    .when(has_any_custom, |el| {
                        el.cursor_pointer()
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.champ_push_undo();
                                this.champ_custom_route = [None; 6];
                                this.champ_sets_list_open = false;
                                this.champ_synced_runes = false;
                                this.champ_imported_build = false;
                                this.draft_sheet_synced = false;
                                cx.notify();
                            }))
                    })
                    .when(!has_any_custom, |el| {
                        el.opacity(0.45).text_color(c(PATYNA_TEXT_SECONDARY))
                    })
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .child(
                        svg()
                            .path("diff/icon-rotate.svg")
                            .size(px(12.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY)),
                    )
                    .child("Reset"),
            )
            .child(
                div()
                    .id("bv-items-sets-toggle")
                    .h(px(34.0))
                    .px(px(12.0))
                    .rounded(px(5.0))
                    .bg(if listing_open {
                        c(PATYNA_HOVER)
                    } else {
                        c(PATYNA_SURFACE)
                    })
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .text_color(c(PATYNA_ACCENT))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.champ_sets_list_open = !this.champ_sets_list_open;
                        cx.notify();
                    }))
                    .child(format!(
                        "{hits_count} matching set{} {}",
                        if hits_count == 1 { "" } else { "s" },
                        if listing_open { "↑" } else { "↓" }
                    )),
            )
            .child(div().flex_1())
            .when(!compact, |el| {
                el.child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(11.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child("WR · Pick rate · Avg. buy time"),
                )
            });

        // ── Expandable matching sets drawer (#setslist) ──
        let sets_drawer = if listing_open {
            let mut rows = div()
                .id("bv-matching-sets-scroll")
                .max_h(px(280.0))
                .overflow_y_scroll()
                .bg(c(PATYNA_COAL))
                .border_b_1()
                .border_color(patyna_border())
                .flex()
                .flex_col();

            if shop.matching_sets.is_empty() {
                rows = rows.child(
                    div()
                        .py(px(22.0))
                        .flex()
                        .justify_center()
                        .text_size(px(12.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child("No matching full sets for this combination."),
                );
            } else {
                for (idx, set) in shop.matching_sets.iter().take(24).enumerate() {
                    let slots = set.slots;
                    rows = rows.child(
                        div()
                            .id(("bv-matching-set", idx))
                            .px(px(16.0))
                            .py(px(9.0))
                            .border_t_1()
                            .border_color(patyna_border_seam())
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(PATYNA_SURFACE)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.champ_push_undo();
                                this.champ_custom_route = [
                                    Some(slots[0]),
                                    Some(slots[1]),
                                    Some(slots[2]),
                                    Some(slots[3]),
                                    Some(slots[4]),
                                    Some(slots[5]),
                                ];
                                this.champ_sets_list_open = false;
                                if this.nav.current().tab == crate::models::AppTab::Draft {
                                    this.draft_setup_tab = crate::models::DraftSetupTab::Overview;
                                    this.draft_sheet_synced = false;
                                } else {
                                    this.champ_tab = ChampionTab::Overview;
                                }
                                this.champ_synced_runes = false;
                                this.champ_imported_build = false;
                                this.show_toast("Item set applied", cx);
                            }))
                            .child(
                                div().flex().items_center().gap(px(7.0)).children(
                                    slots
                                        .iter()
                                        .map(|&id| self.bv_item_icon(id, 30.0, 4.0, false)),
                                ),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.5))
                                    .text_color(patyna_wr_tone(set.win_rate))
                                    .child(format!("{} WR", fmt_pct(set.win_rate))),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.5))
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child(format!("{} games", fmt_int(set.games))),
                            )
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.0))
                                    .text_color(c(PATYNA_ACCENT))
                                    .child("Use set →"),
                            ),
                    );
                }
            }
            Some(rows)
        } else {
            None
        };

        // ── 6-column interactive item shop (.shop) ──
        let has_any_columns = shop.columns.iter().any(|c| !c.is_empty());
        let shop_grid: AnyElement = if !has_any_columns {
            div()
                .py(px(56.0))
                .flex()
                .justify_center()
                .text_size(px(12.5))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("No item slot statistics available for this mode.")
                .into_any_element()
        } else {
            let mut cols = div()
                .px(px(if wide { 18.0 } else { 14.0 }))
                .pb(px(18.0))
                .grid()
                .grid_cols(if compact { 3 } else { 6 })
                .gap(px(if wide { 12.0 } else { 9.0 }));

            for (col_idx, candidates) in shop.columns.iter().enumerate() {
                let col_label = BUILD_SLOT_LABELS[col_idx];
                let mut col_div = div().flex().flex_col().min_w_0().child(
                    div()
                        .h(px(44.0))
                        .px(px(2.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(13.5))
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(col_label),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(11.0))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child(candidates.len().to_string()),
                        ),
                );

                for cand in candidates {
                    let id = cand.item_id;
                    let chosen = self.champ_custom_route[col_idx] == Some(id);
                    let full_name = self
                        .catalog
                        .items
                        .get(&id)
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.0));
                    let short = short_item_name(&full_name);
                    let weak = cand.win_rate < 50.0;
                    let pr_frac = (cand.pick_rate / 100.0).clamp(0.03, 1.0);
                    let tip_view = cx.entity().downgrade();

                    col_div = col_div.child(
                        div()
                            .id(SharedString::from(format!("bv-prod-{col_idx}-{}", id.0)))
                            .mb(px(8.0))
                            .p(px(10.0))
                            .rounded(px(6.0))
                            .bg(if chosen {
                                c(PATYNA_SELECTED_CARD)
                            } else {
                                c(PATYNA_RAISED)
                            })
                            .hover(|s| {
                                s.bg(if chosen {
                                    c(PATYNA_SELECTED_CARD)
                                } else {
                                    c(PATYNA_SURFACE)
                                })
                            })
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .gap(px(7.0))
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.champ_preview_slot = Some((col_idx, id));
                                } else if this.champ_preview_slot == Some((col_idx, id)) {
                                    this.champ_preview_slot = None;
                                }
                                cx.notify();
                            }))
                            .tooltip(move |window, cx| {
                                let weak_ref = tip_view.clone();
                                Tooltip::element(move |_, cx| {
                                    weak_ref
                                        .upgrade()
                                        .map(|e| e.read(cx).bv_item_tooltip(id))
                                        .unwrap_or_else(|| div().into_any_element())
                                })
                                .build(window, cx)
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.champ_push_undo();
                                if this.champ_custom_route[col_idx] == Some(id) {
                                    this.champ_custom_route[col_idx] = None;
                                } else {
                                    this.champ_custom_route[col_idx] = Some(id);
                                }
                                this.champ_synced_runes = false;
                                this.champ_imported_build = false;
                                this.draft_sheet_synced = false;
                                cx.notify();
                            }))
                            // Top line: icon + WR + games
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(self.bv_item_icon(id, 34.0, 4.0, chosen))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(1.0))
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_size(px(12.5))
                                                    .text_color(if weak {
                                                        c(PATYNA_WR_WEAK)
                                                    } else {
                                                        c(PATYNA_ACCENT)
                                                    })
                                                    .child(fmt_pct(cand.win_rate)),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(10.0))
                                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                                    .child(format!(
                                                        "{} games",
                                                        fmt_compact_games_count(cand.games)
                                                    )),
                                            ),
                                    ),
                            )
                            // Short item name
                            .child(
                                div()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.0))
                                    .text_color(if chosen {
                                        c(PATYNA_ACCENT)
                                    } else {
                                        c(PATYNA_TEXT_PRIMARY)
                                    })
                                    .child(short),
                            )
                            // Pick rate bar (.gauge)
                            .child(
                                div()
                                    .w_full()
                                    .h(px(3.0))
                                    .rounded(px(1.5))
                                    .bg(c(PATYNA_HOVER))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(pr_frac))
                                            .rounded(px(1.5))
                                            .bg(c(PATYNA_ACCENT)),
                                    ),
                            )
                            // PR + avg buy time
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.0))
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child(format!("{:.1}% PR", cand.pick_rate))
                                    .child(format!("{}m", cand.avg_time_min)),
                            ),
                    );
                }

                cols = cols.child(col_div);
            }
            cols.into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .child(trail_bar)
            .when_some(sets_drawer, |el, drawer| el.child(drawer))
            .child(shop_grid)
            .into_any_element()
    }
}
