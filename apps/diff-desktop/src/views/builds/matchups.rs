use super::*;

impl DiffDesktopShell {
    pub(super) fn bv_render_matchups_tab(
        &self,
        build: &ChampionBuild,
        _rt: &tokio::runtime::Handle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = filter_and_sort_matchups(
            &build.matchups,
            &self.catalog,
            &self.champ_matchup_search,
            self.champ_matchup_sort,
        );
        let search_field = div()
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(white_a(0.085))
            .bg(c(SURFACE_1))
            .flex()
            .items_center()
            .gap(px(7.0))
            .child(
                svg()
                    .path("diff/icon-search.svg")
                    .size(px(14.0))
                    .text_color(c(TEXT_LOW)),
            )
            .child(
                div().w(px(150.0)).child(
                    Input::new(&self.champ_matchup_input)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .h(px(26.0)),
                ),
            );

        let filters = div()
            .mt(px(14.0))
            .mb(px(14.0))
            .w(px(280.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(9.0))
            .border_1()
            .border_color(white_a(0.085))
            .bg(c(SURFACE_1))
            .children(
                [
                    (MatchupSort::Strong, "Strongest"),
                    (MatchupSort::Weak, "Weakest"),
                    (MatchupSort::Games, "Most played"),
                ]
                .into_iter()
                .map(|(sort, label)| {
                    let active = self.champ_matchup_sort == sort;
                    div()
                        .id(SharedString::from(format!("bv-msort-{label}")))
                        .h(px(26.0))
                        .px(px(12.0))
                        .rounded(px(6.0))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(12.0))
                        .when(active, |el| {
                            el.text_color(c(0x60a5fa)).bg(c_alpha(0x60a5fa, 0.10))
                        })
                        .when(!active, |el| {
                            el.text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.champ_matchup_sort = sort;
                            cx.notify();
                        }))
                        .child(label)
                }),
            );

        let _ = build;

        let mut rows = div().flex().flex_col();
        if list.is_empty() {
            rows = rows.child(
                div()
                    .py(px(64.0))
                    .flex()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child("No matchups found."),
            );
        }
        for m in list {
            let opp = self.catalog.champions.get(&m.opponent_id).cloned();
            let opp_name = opp
                .as_ref()
                .map(|o| o.name.clone())
                .unwrap_or_else(|| format!("#{}", m.opponent_id.0));
            let opp_icon = opp.as_ref().map(|o| o.icon_url.clone());
            let delta = m.delta;
            let neg = delta < 0.0;
            let col_hex = if neg { ACCENT_RED } else { ACCENT_EMERALD };
            let width_pct = (delta.abs() * 10.0).min(50.0);
            let m_clone = m.clone();
            rows = rows.child(
                div()
                    .id(SharedString::from(format!(
                        "bv-matchup-{}",
                        m.opponent_id.0
                    )))
                    .h(px(58.0))
                    .px(px(12.0))
                    .border_b_1()
                    .border_color(white_a(0.085))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(SURFACE_2)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.champ_duel_matchup = Some(m_clone.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_grow(1.8)
                            .flex_basis(px(0.0))
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                opp_icon.as_deref(),
                                &opp_name,
                                32.0,
                                6.0,
                                white_a(0.15),
                                true,
                                true,
                            ))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(13.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(opp_name),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_grow(1.65)
                            .flex_basis(px(0.0))
                            .h(px(6.0))
                            .bg(white_a(0.10))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(-3.0))
                                    .bottom(px(-3.0))
                                    .left(px(0.0))
                                    .right(px(0.0))
                                    .w(px(1.0))
                                    .left(px(0.0))
                                    .bg(white_a(0.38)),
                            )
                            .when(!neg, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top(px(0.0))
                                        .bottom(px(0.0))
                                        .left(px(0.0))
                                        .w(relative(width_pct / 100.0 + 0.5))
                                        .bg(c(col_hex)),
                                )
                            })
                            .when(neg, |el| {
                                el.child(
                                    div()
                                        .absolute()
                                        .top(px(0.0))
                                        .bottom(px(0.0))
                                        .right(px(0.0))
                                        .w(relative(width_pct / 100.0))
                                        .bg(c(col_hex)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(13.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child(fmt_pct(m.win_rate)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(46.0))
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(c(col_hex))
                            .child(format!("{delta:+.1}")),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(54.0))
                            .text_right()
                            .font_family(FONT_MONO)
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(fmt_int(m.matches)),
                    )
                    .child(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(14.0))
                            .text_color(c(0x71717a)),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .pt(px(4.0))
            .child(self.bv_section_head("Lane matchups", Some(search_field.into_any_element())))
            .child(filters)
            .child(rows)
            .into_any_element()
    }
}
