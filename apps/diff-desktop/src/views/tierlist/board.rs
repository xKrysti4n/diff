use super::*;

impl DiffDesktopShell {
    fn tl_render_board_tile(
        &self,
        entry: &RankedEntry,
        tier: Tier,
        m: LayoutMetrics,
        lane_col: Option<usize>,
        request_icon: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let e = &entry.entry;
        let cid = e.champion_id;
        let role = e.role;
        let name = self.catalog.champion_name(cid);
        let tone_hex = tier_hex(tier);
        let wr = e.win_rate;
        let wr_color = wr_tone(wr);
        let tip_sub = format!("{} Tier Â· {} WR", tier_label(tier), fmt_pct(wr));
        let tip_desc = format!("{} games Â· Click for build & matchups", fmt_int(e.matches));
        let tip_name = name.clone();
        let tip_icon = if request_icon {
            self.catalog.champion_icon(cid).and_then(|u| {
                match self.image_cache.get_or_request(u, &self.rt) {
                    ImageLookup::Ready(im) => Some(im),
                    _ => None,
                }
            })
        } else {
            None
        };

        let icon_sz = if self.tl_model.is_matrix() {
            m.board_icon_sz
        } else {
            38.0
        };

        div()
            .id(SharedString::from(format!(
                "board-tile-{}-{:?}",
                cid.0, role
            )))
            .w_full()
            .min_w_0()
            .px(if self.tl_model.is_matrix() {
                px(8.0)
            } else {
                px(6.0)
            })
            .py(px(5.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .hover(|s| s.bg(c(SURFACE_3)))
            .when_some(lane_col, |el, col_ix| {
                el.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    let next = if *hovered {
                        Some(col_ix)
                    } else if this.tl_hovered_role_col == Some(col_ix) {
                        None
                    } else {
                        this.tl_hovered_role_col
                    };
                    if this.tl_hovered_role_col != next {
                        this.tl_hovered_role_col = next;
                        cx.notify();
                    }
                }))
            })
            .tooltip(move |window, cx| {
                let n = tip_name.clone();
                let s = tip_sub.clone();
                let d = tip_desc.clone();
                let ic = tip_icon.clone();
                Tooltip::element(move |_, _| {
                    tooltip_card(n.clone(), Some(s.clone()), Some(d.clone()), ic.clone())
                })
                .build(window, cx)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                let evt = this.tl_model.select_champion(cid, role);
                this.open_champion_from_tierlist(evt, cx);
            }))
            .child(self.tl_champion_icon(cid, icon_sz, 8.0, c_alpha(tone_hex, 0.50), request_icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(if m.width <= 1010.0 && self.tl_model.is_matrix() {
                                px(12.5)
                            } else {
                                px(14.0)
                            })
                            .text_color(c(TEXT_PRIMARY))
                            .child(name),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(11.5))
                            .text_color(wr_color)
                            .child(fmt_pct(wr)),
                    ),
            )
            .into_any_element()
    }

    fn tl_render_board_matrix_header(
        &self,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hovered_col = self.tl_hovered_role_col;
        div()
            .h(px(m.head_h))
            .w_full()
            .flex_shrink_0()
            .rounded_t(px(9.0))
            .bg(c(SURFACE_2))
            .border_b_1()
            .border_color(border_line())
            .flex()
            .items_center()
            .child(
                div()
                    .w(px(m.side))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(c(TEXT_SECONDARY))
                    .child("TIER"),
            )
            .children(ROLES_FIVE.into_iter().enumerate().map(|(col_ix, r)| {
                let col_hovered = hovered_col == Some(col_ix);
                let label = role_display(r);
                div()
                    .id(SharedString::from(format!("matrix-head-{r:?}")))
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if col_hovered {
                        c(ACCENT_ICE)
                    } else {
                        c(0xb9bac3)
                    })
                    .when(col_hovered, |el| el.bg(c_alpha(ACCENT_ICE, 0.055)))
                    .hover(|s| s.bg(c_alpha(ACCENT_ICE, 0.055)).text_color(c(ACCENT_ICE)))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        let next = if *hovered {
                            Some(col_ix)
                        } else if this.tl_hovered_role_col == Some(col_ix) {
                            None
                        } else {
                            this.tl_hovered_role_col
                        };
                        if this.tl_hovered_role_col != next {
                            this.tl_hovered_role_col = next;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tl_model.drill_into_role(r, &this.catalog);
                        this.tl_hovered_role_col = None;
                        this.reset_tl_scroll();
                        cx.notify();
                    }))
                    .child(svg().path(role_icon_path(r)).size(px(17.0)).text_color(
                        if col_hovered {
                            c(ACCENT_ICE)
                        } else {
                            c(0xb9bac3)
                        },
                    ))
                    .when(!m.compact_segments, |el| el.child(label.to_uppercase()))
            }))
            .into_any_element()
    }

    pub(super) fn tl_render_board_view(
        &self,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_matrix = self.tl_model.is_matrix();
        let hovered_col = self.tl_hovered_role_col;
        let packs: Vec<TierPack> = self.tl_model.packs.clone();

        let scroll_y = (-f32::from(self.tl_board_scroll.offset().y)).max(0.0);
        let view_h = f32::from(self.tl_board_scroll.bounds().size.height).max(800.0);
        let vis_top = (scroll_y - 320.0).max(0.0);
        let vis_bot = scroll_y + view_h + 420.0;

        let mut est_y = 0.0f32;
        let pack_elements: Vec<AnyElement> = packs
            .iter()
            .enumerate()
            .map(|(pack_idx, pack)| {
                let pack_h_est = if is_matrix {
                    let max_col = ROLES_FIVE
                        .iter()
                        .map(|&r| {
                            pack.entries
                                .iter()
                                .filter(|e| e.entry.role == Some(r))
                                .count()
                        })
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    (max_col as f32) * 54.0 + 18.0
                } else {
                    let rows = pack.entries.len().div_ceil(m.free_cols).max(1);
                    (rows as f32) * 54.0 + 22.0
                };
                let pack_top = est_y;
                let pack_bot = est_y + pack_h_est;
                est_y = pack_bot;
                let request_icons = pack_bot >= vis_top && pack_top <= vis_bot;

                let tone_hex = tier_hex(pack.tier);
                let tone = c(tone_hex);
                let is_last = pack_idx + 1 == packs.len();

                let rail_label: AnyElement = if pack.tier == Tier::SPlus {
                    div()
                        .flex()
                        .items_start()
                        .font_family(FONT_DISPLAY)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(28.0))
                        .line_height(px(28.0))
                        .text_color(tone)
                        .child("S")
                        .child(
                            div()
                                .text_size(px(19.0))
                                .line_height(px(19.0))
                                .ml(px(1.0))
                                .child("+"),
                        )
                        .into_any_element()
                } else {
                    div()
                        .font_family(FONT_DISPLAY)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(28.0))
                        .line_height(px(28.0))
                        .text_color(tone)
                        .child(tier_label(pack.tier))
                        .into_any_element()
                };

                let body: AnyElement = if is_matrix {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_stretch()
                        .children(ROLES_FIVE.into_iter().enumerate().map(|(col_ix, role)| {
                            let col_entries: Vec<&RankedEntry> = pack
                                .entries
                                .iter()
                                .filter(|e| e.entry.role == Some(role))
                                .collect();
                            let col_hovered = hovered_col == Some(col_ix);

                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(6.0))
                                .py(px(8.0))
                                .when(col_ix > 0, |el| el.border_l_1().border_color(border_seam()))
                                .when(col_hovered, |el| el.bg(c_alpha(ACCENT_ICE, 0.035)))
                                .flex()
                                .flex_col()
                                .justify_start()
                                .gap(px(4.0))
                                .children(if col_entries.is_empty() {
                                    vec![
                                        div()
                                            .w_full()
                                            .flex()
                                            .justify_center()
                                            .text_color(c(TEXT_LOW))
                                            .opacity(0.55)
                                            .child("â€“")
                                            .into_any_element(),
                                    ]
                                } else {
                                    col_entries
                                        .into_iter()
                                        .map(|re| {
                                            self.tl_render_board_tile(
                                                re,
                                                pack.tier,
                                                m,
                                                Some(col_ix),
                                                request_icons,
                                                cx,
                                            )
                                        })
                                        .collect()
                                })
                        }))
                        .into_any_element()
                } else {
                    let chunks: Vec<&[RankedEntry]> = pack.entries.chunks(m.free_cols).collect();
                    div()
                        .flex_1()
                        .min_w_0()
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(chunks.into_iter().map(|chunk| {
                            let pad_slots = m.free_cols.saturating_sub(chunk.len());
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .children(chunk.iter().map(|re| {
                                    div().flex_1().min_w_0().child(self.tl_render_board_tile(
                                        re,
                                        pack.tier,
                                        m,
                                        None,
                                        request_icons,
                                        cx,
                                    ))
                                }))
                                .children((0..pad_slots).map(|_| div().flex_1().min_w_0()))
                        }))
                        .into_any_element()
                };

                div()
                    .w_full()
                    .flex()
                    .items_stretch()
                    .bg(white_a(0.015))
                    .border_b_1()
                    .border_color(border_line())
                    .when(is_last, |el| el.rounded_b(px(9.0)).overflow_hidden())
                    .child(
                        div()
                            .relative()
                            .w(px(m.side))
                            .min_h(px(m.row_h))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .bg(c_alpha(tone_hex, 0.055))
                            .border_r_1()
                            .border_color(border_seam())
                            .pt(px(16.0))
                            .flex()
                            .items_start()
                            .justify_center()
                            .child(
                                img(tier_cell_dither_image(tone_hex))
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(px(2.0))
                                    .bg(c_alpha(tone_hex, 0.70)),
                            )
                            .child(rail_label),
                    )
                    .child(body)
                    .into_any_element()
            })
            .collect();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(m.pad))
            .flex()
            .flex_col()
            .when(
                self.tl_model.loading && !self.tl_model.entries.is_empty(),
                |el| el.opacity(0.65),
            )
            .when(is_matrix, |el| {
                el.child(self.tl_render_board_matrix_header(m, cx))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("board-scroll-region")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.tl_board_scroll)
                            .flex()
                            .flex_col()
                            .when(!is_matrix, |el| {
                                el.rounded_t(px(9.0))
                                    .border_t_1()
                                    .border_color(border_line())
                            })
                            .children(pack_elements),
                    )
                    .child(Scrollbar::vertical(&self.tl_board_scroll)),
            )
            .into_any_element()
    }
}
