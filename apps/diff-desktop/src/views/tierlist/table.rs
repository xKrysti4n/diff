use super::*;

impl DiffDesktopShell {
    fn tl_render_table_header(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let is_ranked = self.tl_model.is_ranked();
        let sort_field = self.tl_model.sort_field;
        let sort_dir = self.tl_model.sort_dir;

        let sort_btn =
            |field: SortField, label: &'static str, align_end: bool, cx: &mut Context<Self>| {
                let active = sort_field == Some(field);
                let arrow_path = if sort_dir == SortDir::Asc {
                    "diff/icon-arrow-up.svg"
                } else {
                    "diff/icon-arrow-down.svg"
                };
                div()
                    .id(SharedString::from(format!("sort-{field:?}")))
                    .h_full()
                    .w_full()
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .when(align_end, |el| el.justify_end().pr(px(4.0)))
                    .when(!align_end, |el| el.justify_center())
                    .gap(px(4.0))
                    .cursor_pointer()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if active {
                        c(TEXT_PRIMARY)
                    } else {
                        c(TEXT_SECONDARY)
                    })
                    .hover(|s| s.bg(white_a(0.045)).text_color(c(0xffffff)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tl_model.toggle_sort(field, &this.catalog);
                        this.reset_tl_scroll();
                        cx.notify();
                    }))
                    .child(label.to_uppercase())
                    .when(active, |el| {
                        el.child(
                            svg()
                                .path(arrow_path)
                                .size(px(12.0))
                                .text_color(c(TEXT_PRIMARY)),
                        )
                    })
            };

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
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(c(TEXT_SECONDARY))
            .child(
                div()
                    .w(px(m.side))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child("TIER"),
            )
            .when(m.show_pos, |el| {
                el.child(
                    div()
                        .w(px(44.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_center()
                        .child("#"),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(150.0))
                    .pl(if m.show_pos { px(2.0) } else { px(8.0) })
                    .child("CHAMPION"),
            )
            .when(is_ranked, |el| {
                el.child(
                    div()
                        .w(px(64.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_center()
                        .child("ROLE"),
                )
            })
            .child(
                div()
                    .w(if m.show_meter { px(164.0) } else { px(88.0) })
                    .h_full()
                    .flex_shrink_0()
                    .child(sort_btn(SortField::WinRate, "Win rate", false, cx)),
            )
            .child(div().w(px(88.0)).h_full().flex_shrink_0().child(sort_btn(
                SortField::PickRate,
                "Pick",
                false,
                cx,
            )))
            .when(is_ranked, |el| {
                el.child(div().w(px(84.0)).h_full().flex_shrink_0().child(sort_btn(
                    SortField::BanRate,
                    "Ban",
                    false,
                    cx,
                )))
                .when(m.show_counters, |el2| {
                    el2.child(
                        div()
                            .w(px(118.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .child("COUNTERS"),
                    )
                })
            })
            .when(m.show_games, |el| {
                el.child(div().w(px(94.0)).h_full().flex_shrink_0().child(sort_btn(
                    SortField::Matches,
                    "Games",
                    true,
                    cx,
                )))
            })
            .child(div().w(px(38.0)).flex_shrink_0())
            .into_any_element()
    }

    fn tl_render_virtual_row(
        &self,
        ix: usize,
        row: &VirtualTableRow,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entry = &row.item.entry;
        let is_ranked = self.tl_model.is_ranked();
        let tone_hex = tier_hex(row.tier);
        let tone = c(tone_hex);
        let name = self.catalog.champion_name(entry.champion_id);
        let wr = entry.win_rate;
        let wr_color = wr_tone(wr);
        let diff = wr - 50.0;
        let fill_frac = ((wr - 45.0) / 10.0).clamp(0.0, 1.0);
        let cid = entry.champion_id;
        let role = entry.role;

        let tier_badge: AnyElement = if row.is_first_in_tier {
            if row.tier == Tier::SPlus {
                div()
                    .flex()
                    .items_start()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(26.0))
                    .line_height(px(26.0))
                    .text_color(tone)
                    .child("S")
                    .child(
                        div()
                            .text_size(px(18.0))
                            .line_height(px(18.0))
                            .ml(px(1.0))
                            .child("+"),
                    )
                    .into_any_element()
            } else {
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(26.0))
                    .line_height(px(26.0))
                    .text_color(tone)
                    .child(tier_label(row.tier))
                    .into_any_element()
            }
        } else {
            div().into_any_element()
        };

        div()
            .id(SharedString::from(format!(
                "tl-row-{ix}-{}-{:?}",
                cid.0, role
            )))
            .h(px(m.row_h))
            .w_full()
            .flex()
            .items_center()
            .bg(white_a(0.015))
            .when(row.is_last_in_tier, |el| {
                el.border_b_1().border_color(border_line())
            })
            .child(
                div()
                    .relative()
                    .w(px(m.side))
                    .h_full()
                    .flex_shrink_0()
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(c_alpha(tone_hex, 0.09), 0.0),
                        linear_color_stop(c_alpha(tone_hex, 0.02), 1.0),
                    ))
                    .border_r_1()
                    .border_color(border_seam())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.0))
                            .bg(c_alpha(tone_hex, 0.70)),
                    )
                    .child(tier_badge),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tl-row-body-{ix}")))
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .when(!row.is_first_in_tier, |el| {
                        el.border_t_1().border_color(border_seam())
                    })
                    .hover(|s| s.bg(c(SURFACE_2)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let evt = this.tl_model.select_champion(cid, role);
                        this.open_champion_from_tierlist(evt, cx);
                    }))
                    .when(m.show_pos, |el| {
                        el.child(
                            div()
                                .w(px(44.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .font_family(FONT_MONO)
                                .text_size(px(12.0))
                                .text_color(c(TEXT_LOW))
                                .child(row.item.pos.to_string()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(150.0))
                            .pl(if m.show_pos { px(0.0) } else { px(8.0) })
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .overflow_hidden()
                            .child(self.tl_champion_icon(
                                cid,
                                m.icon_sz,
                                8.0,
                                c_alpha(tone_hex, 0.50),
                                true,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(14.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(name.clone()),
                            ),
                    )
                    .when(is_ranked, |el| {
                        el.child(
                            div()
                                .w(px(64.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .when_some(role, |r_el, r| {
                                    r_el.child(
                                        svg()
                                            .path(role_icon_path(r))
                                            .size(px(19.0))
                                            .text_color(c(0xb4b4bf)),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .w(if m.show_meter { px(164.0) } else { px(88.0) })
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(13.0))
                                    .text_color(wr_color)
                                    .child(fmt_pct(wr)),
                            )
                            .when(m.show_meter, |el| {
                                let delta_title = format!(
                                    "{}{:.1} pp vs 50%",
                                    if diff >= 0.0 { "+" } else { "" },
                                    diff
                                );
                                let sub = format!("{name} win rate");
                                let active_segs = (fill_frac * 13.0).round() as usize;
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("wr-meter-{ix}")))
                                        .relative()
                                        .w(px(52.0))
                                        .h(px(12.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(2.0))
                                        .tooltip(move |window, cx| {
                                            let t = delta_title.clone();
                                            let s = sub.clone();
                                            Tooltip::element(move |_, _| {
                                                tooltip_card(t.clone(), Some(s.clone()), None, None)
                                            })
                                            .build(window, cx)
                                        })
                                        .children((0..13).map(|seg_ix| {
                                            div().w(px(2.0)).h(px(10.0)).bg(
                                                if seg_ix < active_segs {
                                                    wr_color
                                                } else {
                                                    white_a(0.13)
                                                },
                                            )
                                        }))
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(25.0))
                                                .top(px(-1.0))
                                                .bottom(px(-1.0))
                                                .w(px(1.0))
                                                .bg(white_a(0.60)),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(88.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(13.0))
                            .text_color(c(TEXT_STAT))
                            .child(fmt_pct(entry.pick_rate)),
                    )
                    .when(is_ranked, |el| {
                        el.child(
                            div()
                                .w(px(84.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .font_family(FONT_MONO)
                                .text_size(px(13.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child(fmt_pct(entry.ban_rate)),
                        )
                        .when(m.show_counters, |el2| {
                            el2.child(
                                div()
                                    .w(px(118.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .children(if entry.counters.is_empty() {
                                        vec![
                                            div()
                                                .text_color(c(TEXT_LOW))
                                                .opacity(0.55)
                                                .child("â€”")
                                                .into_any_element(),
                                        ]
                                    } else {
                                        entry
                                            .counters
                                            .iter()
                                            .take(3)
                                            .enumerate()
                                            .map(|(c_ix, &counter_id)| {
                                                let counter_name =
                                                    self.catalog.champion_name(counter_id);
                                                let parent_name = name.clone();
                                                let tip_icon = self
                                                    .catalog
                                                    .champion_icon(counter_id)
                                                    .and_then(|u| {
                                                        match self
                                                            .image_cache
                                                            .get_or_request(u, &self.rt)
                                                        {
                                                            ImageLookup::Ready(im) => Some(im),
                                                            _ => None,
                                                        }
                                                    });
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "ctr-{ix}-{c_ix}-{}",
                                                        counter_id.0
                                                    )))
                                                    .cursor_pointer()
                                                    .tooltip(move |window, cx| {
                                                        let cn = counter_name.clone();
                                                        let pn = parent_name.clone();
                                                        let ic = tip_icon.clone();
                                                        Tooltip::element(move |_, _| {
                                                            tooltip_card(
                                                                format!("{cn} counters {pn}"),
                                                                Some("Hard Counter".into()),
                                                                Some(
                                                                    "Click to open build & matchups"
                                                                        .into(),
                                                                ),
                                                                ic.clone(),
                                                            )
                                                        })
                                                        .build(window, cx)
                                                    })
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation();
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let evt = this
                                                            .tl_model
                                                            .select_champion(counter_id, role);
                                                        this.open_champion_from_tierlist(evt, cx);
                                                    }))
                                                    .child(self.tl_champion_icon(
                                                        counter_id,
                                                        m.counter_sz,
                                                        6.0,
                                                        border_high(),
                                                        true,
                                                    ))
                                                    .into_any_element()
                                            })
                                            .collect()
                                    }),
                            )
                        })
                    })
                    .when(m.show_games, |el| {
                        el.child(
                            div()
                                .w(px(94.0))
                                .flex_shrink_0()
                                .pr(px(4.0))
                                .flex()
                                .justify_end()
                                .font_family(FONT_MONO)
                                .text_size(px(12.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child(fmt_int(entry.matches)),
                        )
                    })
                    .child(
                        div()
                            .w(px(38.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .child(
                                svg()
                                    .path("diff/icon-chevron-right.svg")
                                    .size(px(15.0))
                                    .text_color(c(TEXT_DIM)),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn tl_render_table_view(
        &self,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_count = self.tl_model.table_rows.len();
        let entity = cx.entity().clone();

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
            .child(self.tl_render_table_header(m, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        uniform_list(
                            "tierlist-virtual-table",
                            row_count,
                            move |range, _window, cx| {
                                let view = entity.read(cx);
                                let prefetch_start = range.start.saturating_sub(ROW_OVERSCAN);
                                let prefetch_end =
                                    (range.end + ROW_OVERSCAN).min(view.tl_model.table_rows.len());
                                for idx in prefetch_start..prefetch_end {
                                    if let Some(tr) = view.tl_model.table_rows.get(idx) {
                                        if let Some(url) =
                                            view.catalog.champion_icon(tr.item.entry.champion_id)
                                        {
                                            let _ = view.image_cache.get_or_request(url, &view.rt);
                                        }
                                        for &ctr in tr.item.entry.counters.iter().take(3) {
                                            if let Some(url) = view.catalog.champion_icon(ctr) {
                                                let _ =
                                                    view.image_cache.get_or_request(url, &view.rt);
                                            }
                                        }
                                    }
                                }
                                entity.update(cx, |this, cx| {
                                    range
                                        .filter_map(|ix| {
                                            this.tl_model.table_rows.get(ix).cloned().map(|tr| {
                                                this.tl_render_virtual_row(ix, &tr, m, cx)
                                            })
                                        })
                                        .collect::<Vec<_>>()
                                })
                            },
                        )
                        .size_full()
                        .track_scroll(&self.tl_table_scroll),
                    )
                    .child(Scrollbar::vertical(&self.tl_table_scroll)),
            )
            .into_any_element()
    }
}
