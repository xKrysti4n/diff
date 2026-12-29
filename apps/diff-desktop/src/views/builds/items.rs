use super::*;

impl DiffDesktopShell {
    pub(super) fn bv_render_items_tab(
        &self,
        build: &ChampionBuild,
        choices: &[BuildChoice],
        selected_idx: usize,
        _rt: &tokio::runtime::Handle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let total_games = build.analytics.total_games;
        let sets = build_item_sets_for_size(build, self.champ_set_size);
        let set_sizes = [2usize, 3, 4, 5];

        let count_selector = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(white_a(0.085))
            .bg(c(SURFACE_1))
            .child(
                div()
                    .mx(px(7.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(11.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child("Items"),
            )
            .children(set_sizes.into_iter().map(|k| {
                let active = self.champ_set_size == k;
                div()
                    .id(SharedString::from(format!("bv-setsize-{k}")))
                    .h(px(26.0))
                    .min_w(px(32.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .when(active, |el| {
                        el.text_color(c(SELF_ACCENT)).bg(c_alpha(SELF_ACCENT, 0.09))
                    })
                    .when(!active, |el| {
                        el.text_color(c(TEXT_SECONDARY))
                            .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.champ_set_size = k;
                        cx.notify();
                    }))
                    .child(k.to_string())
            }));

        let accent_hex = self.active_accent_hex();
        let cap = |span: &'static str, align_left: bool| {
            div()
                .when(align_left, |el| el.text_left())
                .when(!align_left, |el| el.text_right())
                .child(span)
        };

        let mut rows = div().flex().flex_col();
        for (idx, set) in sets.iter().enumerate() {
            let pick_pct = if total_games > 0 {
                (set.games as f32 * 100.0) / total_games as f32
            } else {
                set.pick_rate
            };
            let is_current = idx == selected_idx;
            let mut core = div().flex().items_center().gap(px(4.0));
            for (i_idx, it) in set.items.iter().enumerate() {
                core = core.child(self.bv_item_icon(
                    it.item_id,
                    34.0,
                    6.0,
                    self.champ_hovered_item == Some(it.item_id),
                ));
                if i_idx + 1 < set.items.len() {
                    core = core.child(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(12.0))
                            .text_color(c(0x71717a)),
                    );
                }
            }
            let mut left = div().flex().flex_col().items_start().text_left();
            if idx < choices.len() {
                let label = choices[idx].label;
                let icon = choices[idx].icon;
                left = left.child(
                    div()
                        .id(("bv-apply", idx))
                        .mb(px(9.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(12.0))
                        .text_color(if is_current {
                            c(accent_hex)
                        } else {
                            c(TEXT_PRIMARY)
                        })
                        .hover(|s| s.text_color(c(accent_hex)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.champ_selected_core_idx = idx;
                            this.champ_tab = ChampionTab::Overview;
                            cx.notify();
                        }))
                        .child(svg().path(icon).size(px(14.0)).text_color(if is_current {
                            c(accent_hex)
                        } else {
                            c(TEXT_PRIMARY)
                        }))
                        .child(label),
                );
            }
            left = left.child(core);

            let right_chev = if idx < choices.len() {
                div()
                    .id(("bv-use-set", idx))
                    .flex()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(c(TEXT_SECONDARY))
                    .hover(|s| s.text_color(c(0xffffff)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.champ_selected_core_idx = idx;
                        this.champ_tab = ChampionTab::Overview;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(16.0))
                            .text_color(c(TEXT_SECONDARY)),
                    )
                    .into_any_element()
            } else {
                div().into_any_element()
            };

            rows = rows.child(
                div()
                    .relative()
                    .py(px(14.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(white_a(0.085))
                    .when(is_current, |el| {
                        el.bg(linear_gradient(
                            90.0,
                            linear_color_stop(c_alpha(accent_hex, 0.09), 0.0),
                            linear_color_stop(c_alpha(accent_hex, 0.0), 0.92),
                        ))
                        .border_l_1()
                        .border_color(c(accent_hex))
                    })
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_grow(2.0)
                            .flex_basis(px(265.0))
                            .min_w(px(200.0))
                            .child(left),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(13.0))
                            .text_color(c(0x60a5fa))
                            .child(fmt_pct(set.win_rate)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_end()
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child(fmt_pct(pick_pct))
                            .child(
                                div()
                                    .mt(px(6.0))
                                    .w(px(52.0))
                                    .h(px(3.0))
                                    .bg(c(SURFACE_2))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(px(52.0 * pick_pct.clamp(0.0, 100.0) / 100.0))
                                            .bg(c(accent_hex)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_right()
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(fmt_int(set.games)),
                    )
                    .child(div().w(px(26.0)).flex().justify_center().child(right_chev)),
            );
        }

        // Boots & Starting items
        let boots_rows: Vec<AnyElement> = build
            .analytics
            .boots
            .iter()
            .filter(|b| b.item_id.is_some())
            .take(4)
            .enumerate()
            .map(|(i, b)| {
                let id = b.item_id.unwrap();
                let info = self.catalog.items.get(&id);
                let name = info
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| format!("#{}", id.0));
                let pick_pct = if total_games > 0 {
                    (b.games as f32 * 100.0) / total_games as f32
                } else {
                    b.pick_rate
                };
                self.bv_small_stat_row(
                    i > 0,
                    vec![self.bv_item_icon(id, 34.0, 6.0, false)],
                    name,
                    format!("{} games", fmt_int(b.games)),
                    format!("{} pick", fmt_pct(pick_pct)),
                    fmt_pct(b.win_rate),
                )
            })
            .collect();
        let start_rows: Vec<AnyElement> = build
            .analytics
            .starting_sets
            .iter()
            .take(4)
            .enumerate()
            .map(|(idx, st)| {
                let first_item = st.items.first().map(|x| x.item_id);
                let name = first_item
                    .and_then(|id| self.catalog.items.get(&id))
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| "Starter Set".into());
                let pick_pct = if total_games > 0 {
                    (st.games as f32 * 100.0) / total_games as f32
                } else {
                    st.pick_rate
                };
                let icons: Vec<AnyElement> = st
                    .items
                    .iter()
                    .take(2)
                    .map(|it| self.bv_item_icon(it.item_id, 34.0, 6.0, false))
                    .collect();
                self.bv_small_stat_row(
                    idx > 0,
                    icons,
                    name,
                    format!("{} games", fmt_int(st.games)),
                    format!("{} pick", fmt_pct(pick_pct)),
                    fmt_pct(st.win_rate),
                )
            })
            .collect();

        let boots_h2 = div()
            .mb(px(8.0))
            .font_family(FONT_DISPLAY)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(16.0))
            .text_color(c(TEXT_PRIMARY))
            .child("Boots");
        let start_h2 = div()
            .mb(px(8.0))
            .font_family(FONT_DISPLAY)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(16.0))
            .text_color(c(TEXT_PRIMARY))
            .child("Starting items");

        let small_data = div()
            .mt(px(22.0))
            .mb(px(22.0))
            .grid()
            .grid_cols(2)
            .gap(px(32.0))
            .child(div().flex().flex_col().child(boots_h2).children(boots_rows))
            .child(div().flex().flex_col().child(start_h2).children(start_rows));

        // Situational
        let situ_el: Option<AnyElement> = if build.items.situational.is_empty() {
            None
        } else {
            Some(
                div()
                    .pt(px(18.0))
                    .border_t_1()
                    .border_color(white_a(0.085))
                    .child(
                        div()
                            .mb(px(14.0))
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(16.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child("Situational items"),
                    )
                    .child(div().grid().grid_cols(4).gap(px(12.0)).children(
                        build.items.situational.iter().map(|&id| {
                            let info = self.catalog.items.get(&id);
                            let name = info
                                .map(|i| i.name.clone())
                                .unwrap_or_else(|| format!("#{}", id.0));
                            let sub = info
                                .map(|i| {
                                    if i.gold > 0 {
                                        format!("{}g", fmt_int(i.gold))
                                    } else {
                                        "Situational".into()
                                    }
                                })
                                .unwrap_or_else(|| "Situational".into());
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .p(px(6.0))
                                .rounded(px(8.0))
                                .hover(|s| s.bg(c(SURFACE_3)))
                                .child(self.bv_item_icon(id, 34.0, 6.0, false))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .items_start()
                                        .child(
                                            div()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(12.0))
                                                .text_color(c(TEXT_PRIMARY))
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_MONO)
                                                .text_size(px(10.0))
                                                .text_color(c(TEXT_SECONDARY))
                                                .child(sub),
                                        ),
                                )
                        }),
                    ))
                    .into_any_element(),
            )
        };

        div()
            .flex()
            .flex_col()
            .child(self.bv_section_head("Core item sets", Some(count_selector.into_any_element())))
            .child(
                div()
                    .mt(px(14.0))
                    .px(px(12.0))
                    .h(px(36.0))
                    .rounded_t(px(8.0))
                    .bg(c(SURFACE_2))
                    .border_b_1()
                    .border_color(white_a(0.085))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(10.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child(
                        div()
                            .flex_grow(2.0)
                            .flex_basis(px(265.0))
                            .min_w(px(200.0))
                            .child(cap("Item order", true)),
                    )
                    .child(div().flex_1().text_right().child("Win rate"))
                    .child(div().flex_1().text_right().child("Pick rate"))
                    .child(div().flex_1().text_right().child("Games"))
                    .child(div().w(px(26.0))),
            )
            .when(sets.is_empty(), |el| {
                el.child(
                    div()
                        .py(px(48.0))
                        .flex()
                        .justify_center()
                        .text_size(px(12.0))
                        .text_color(c(TEXT_MUTED))
                        .child("No item set statistics available for this mode."),
                )
            })
            .when(!sets.is_empty(), |el| el.child(rows))
            .child(small_data)
            .when_some(situ_el, |el, s| el.child(s))
            .into_any_element()
    }

    fn bv_small_stat_row(
        &self,
        divider: bool,
        icons: Vec<AnyElement>,
        name: String,
        games: String,
        pick: String,
        wr: String,
    ) -> AnyElement {
        div()
            .min_h(px(55.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .when(divider, |el| el.border_t_1().border_color(white_a(0.06)))
            .child(div().flex().items_center().gap(px(5.0)).children(icons))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child(name),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(10.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(games),
                    ),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(px(12.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child(pick),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(13.0))
                    .text_color(c(0x60a5fa))
                    .child(wr),
            )
            .into_any_element()
    }
}
