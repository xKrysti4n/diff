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
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .when(align_end, |el| el.justify_end().pr(px(4.0)))
                    .when(!align_end, |el| el.justify_center())
                    .gap(px(4.0))
                    .cursor_pointer()
                    .font_family(FONT_MONO)
                    .text_size(px(11.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(if active {
                        c(PATYNA_ACCENT)
                    } else {
                        c(PATYNA_TEXT_SECONDARY)
                    })
                    .hover(|s| s.bg(c(PATYNA_HOVER)).text_color(c(PATYNA_ACCENT)))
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
                                .text_color(c(PATYNA_ACCENT)),
                        )
                    })
            };

        div()
            .h(px(m.head_h))
            .w_full()
            .flex_shrink_0()
            .bg(c(PATYNA_SURFACE))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .font_family(FONT_MONO)
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(c(PATYNA_TEXT_SECONDARY))
            .child(
                div()
                    .id("table-tier-col-head")
                    .w(px(m.side))
                    .h_full()
                    .flex_shrink_0()
                    .border_r_1()
                    .border_color(patyna_border())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(if self.tl_model.tier.is_some() {
                        c(PATYNA_ACCENT)
                    } else {
                        c(PATYNA_TEXT_SECONDARY)
                    })
                    .when(self.tl_model.tier.is_some(), |el| {
                        el.cursor_pointer()
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .tooltip(|window, cx| {
                                Tooltip::element(|_, _| {
                                    tooltip_card("Show all tiers".into(), None, None, None)
                                })
                                .build(window, cx)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tl_model.select_tier(None, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                    })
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
                    .pl(if m.show_pos { px(2.0) } else { px(10.0) })
                    .child("CHAMPION"),
            )
            .when(is_ranked, |el| {
                el.child(
                    div()
                        .w(px(68.0))
                        .flex_shrink_0()
                        .flex()
                        .justify_center()
                        .child("ROLE"),
                )
            })
            .child(
                div()
                    .w(if m.show_meter { px(170.0) } else { px(88.0) })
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
                            .w(px(120.0))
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
        let tone_hex = patyna_tier_hex(row.tier);
        let tone = c(tone_hex);
        let name = self.catalog.champion_name(entry.champion_id);
        let wr = entry.win_rate;
        let wr_color = patyna_wr_tone(wr);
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
                    .text_size(px(28.0))
                    .line_height(px(28.0))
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
                    .text_size(px(28.0))
                    .line_height(px(28.0))
                    .text_color(tone)
                    .child(tier_label(row.tier))
                    .into_any_element()
            }
        } else {
            div().into_any_element()
        };

        let row_tier = row.tier;
        let tier_filtered = self.tl_model.tier == Some(row_tier);
        let (rail_variant, _, table_opacity) = patyna_tier_rail_style(row_tier);
        let rail_dither_w = (m.side - 3.0).max(24.0);
        let tier_total_h = row.tier_row_count as f32 * m.row_h;
        let (rail_dither_rows, rail_dither_h) =
            patyna_rail_dither_layout(rail_variant, rail_dither_w, (tier_total_h - 48.0).max(0.0));
        let rail_eff_opacity = if rail_dither_rows <= 8 {
            table_opacity * 0.72
        } else {
            table_opacity
        };
        let row_bottom_offset = row.rows_from_tier_end as f32 * m.row_h;
        let show_rail_dither = rail_dither_rows > 0 && row_bottom_offset < rail_dither_h;
        let rail_tip = if tier_filtered {
            format!(
                "Showing {} tier only · Click to show all",
                tier_label(row_tier)
            )
        } else {
            format!("Filter {} tier only", tier_label(row_tier))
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
            .bg(c(PATYNA_BASE))
            .when(row.is_last_in_tier, |el| {
                el.border_b_1().border_color(patyna_border())
            })
            // Shared Tier Rail (clicking filters to this tier, clicking again clears filter)
            .child(
                div()
                    .id(SharedString::from(format!("table-tier-rail-{ix}")))
                    .relative()
                    .w(px(m.side))
                    .h_full()
                    .flex_shrink_0()
                    .overflow_hidden()
                    .bg(if tier_filtered {
                        c(PATYNA_SURFACE)
                    } else {
                        c(PATYNA_RAISED)
                    })
                    .border_r_1()
                    .border_color(patyna_border())
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
                    .tooltip(move |window, cx| {
                        let t = rail_tip.clone();
                        Tooltip::element(move |_, _| tooltip_card(t.clone(), None, None, None))
                            .build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tl_model.toggle_tier(row_tier, &this.catalog);
                        this.reset_tl_scroll();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(c_alpha(tone_hex, if tier_filtered { 0.06 } else { 0.03 })),
                    )
                    // Seamless per-tier cascading Bayer dither anchored at the bottom of each tier
                    .when(show_rail_dither, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(2.0))
                                .right_0()
                                .bottom(px(-row_bottom_offset))
                                .h(px(rail_dither_h))
                                .child(
                                    img(patyna_rail_dither_image(
                                        tone_hex,
                                        rail_eff_opacity,
                                        rail_variant,
                                        rail_dither_rows,
                                    ))
                                    .w_full()
                                    .h_full()
                                    .object_fit(ObjectFit::Fill),
                                ),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(if tier_filtered { px(3.0) } else { px(2.0) })
                            .bg(c_alpha(tone_hex, if tier_filtered { 1.0 } else { 0.72 })),
                    )
                    .child(div().relative().child(tier_badge)),
            )
            // Data row body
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
                        el.border_t_1().border_color(patyna_border_seam())
                    })
                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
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
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child(row.item.pos.to_string()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(150.0))
                            .pl(if m.show_pos { px(0.0) } else { px(10.0) })
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .overflow_hidden()
                            .child(self.tl_champion_icon(
                                cid,
                                m.icon_sz,
                                5.0,
                                c_alpha(PATYNA_TEXT_PRIMARY, 0.16),
                                true,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(14.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY))
                                    .child(name.clone()),
                            ),
                    )
                    .when(is_ranked, |el| {
                        el.child(
                            div()
                                .w(px(68.0))
                                .h_full()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .when_some(role, |r_el, r| {
                                    let tip = format!("Filter by {}", role_display(r));
                                    r_el.child(
                                        div()
                                            .id(SharedString::from(format!("row-role-{ix}")))
                                            .w(px(30.0))
                                            .h(px(30.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                                            .tooltip(move |window, cx| {
                                                let t = tip.clone();
                                                Tooltip::element(move |_, _| {
                                                    tooltip_card(t.clone(), None, None, None)
                                                })
                                                .build(window, cx)
                                            })
                                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation();
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let next = if this.tl_model.role == Some(r) {
                                                    None
                                                } else {
                                                    Some(r)
                                                };
                                                this.tl_model.select_role(next, &this.catalog);
                                                this.reset_tl_scroll();
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path(role_icon_path(r))
                                                    .size(px(18.0))
                                                    .text_color(c(PATYNA_TEXT_SECONDARY)),
                                            ),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .w(if m.show_meter { px(170.0) } else { px(88.0) })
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
                                        .w(px(63.0))
                                        .h(px(14.0))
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
                                            div().w(px(3.0)).h(px(11.0)).bg(
                                                if seg_ix < active_segs {
                                                    wr_color
                                                } else {
                                                    c_alpha(PATYNA_TEXT_SECONDARY, 0.22)
                                                },
                                            )
                                        }))
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(31.0))
                                                .top(px(-1.0))
                                                .bottom(px(-1.0))
                                                .w(px(1.0))
                                                .bg(c_alpha(PATYNA_TEXT_PRIMARY, 0.78)),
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
                            .text_color(c(PATYNA_TEXT_NUM))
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
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child(fmt_pct(entry.ban_rate)),
                        )
                        .when(m.show_counters, |el2| {
                            el2.child(
                                div()
                                    .w(px(120.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .children(if entry.counters.is_empty() {
                                        vec![
                                            div()
                                                .text_color(c(PATYNA_TEXT_MUTED))
                                                .child("—")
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
                                                        4.0,
                                                        c_alpha(PATYNA_TEXT_PRIMARY, 0.16),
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
                                .text_size(px(12.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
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
                                    .text_color(c(PATYNA_TEXT_MUTED)),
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
            .w_full()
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
