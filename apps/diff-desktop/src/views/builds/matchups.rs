use super::*;

impl DiffDesktopShell {
    pub(super) fn bv_render_matchups_tab(
        &self,
        build: &ChampionBuild,
        active_role: Option<Role>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list = filter_and_sort_matchups(
            &build.matchups,
            &self.catalog,
            &self.champ_matchup_search,
            self.champ_matchup_sort,
        );
        let choices = build_choices(build);
        let champ_name = self.catalog.champion_name(build.champion_id).to_uppercase();
        let role_for_open = build.role.or(active_role);

        let search_field = div()
            .h(px(32.0))
            .px(px(10.0))
            .rounded(px(5.0))
            .bg(c(PATYNA_COAL))
            .border_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(7.0))
            .child(
                svg()
                    .path("diff/icon-search.svg")
                    .size(px(13.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            )
            .child(
                div().w(px(164.0)).child(
                    Input::new(&self.champ_matchup_input)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .h(px(26.0)),
                ),
            );

        let sort_bar = div()
            .px(px(16.0))
            .pb(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .p(px(3.0))
                    .rounded(px(6.0))
                    .bg(c(PATYNA_COAL))
                    .border_1()
                    .border_color(patyna_border())
                    .flex()
                    .items_center()
                    .gap(px(2.0))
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
                                .px(px(11.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(12.0))
                                .when(active, |el| {
                                    el.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT))
                                })
                                .when(!active, |el| {
                                    el.text_color(c(PATYNA_TEXT_SECONDARY))
                                        .hover(|s| s.text_color(c(PATYNA_TEXT_PRIMARY)))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.champ_matchup_sort = sort;
                                    cx.notify();
                                }))
                                .child(label)
                        }),
                    ),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .text_size(px(10.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child(format!("{champ_name} WIN RATE")),
            );

        let mut rows = div().flex().flex_col();
        if list.is_empty() {
            rows = rows.child(
                div()
                    .py(px(56.0))
                    .flex()
                    .justify_center()
                    .text_size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child("No matchups found."),
            );
        }

        for m in list {
            let opp_id = m.opponent_id;
            let opp_name = self.catalog.champion_name(opp_id);
            let opp_icon = self.catalog.champion_icon(opp_id);
            let suggested_idx = model::suggested_variant_for_matchup(&m, &choices);
            let suggested_label = choices
                .get(suggested_idx)
                .map(|c| c.label)
                .unwrap_or("Recommended");
            let selected = self.champ_selected_opponent == Some(opp_id);
            let delta_col = if m.delta >= 0.0 {
                c(PATYNA_ACCENT)
            } else {
                c(PATYNA_WR_WEAK)
            };

            rows = rows.child(
                div()
                    .id(SharedString::from(format!("bv-matchup-{}", opp_id.0)))
                    .h(px(62.0))
                    .px(px(18.0))
                    .border_t_1()
                    .border_color(patyna_border())
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .cursor_pointer()
                    .when(selected, |el| {
                        el.bg(linear_gradient(
                            90.0,
                            linear_color_stop(c(PATYNA_SELECTED_ROW), 0.0),
                            linear_color_stop(c_alpha(PATYNA_SELECTED_ROW, 0.0), 1.0),
                        ))
                    })
                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_build_opponent(Some(opp_id), cx);
                    }))
                    .child(game_icon(
                        &self.image_cache,
                        &self.rt,
                        opp_icon,
                        &opp_name,
                        36.0,
                        5.0,
                        patyna_border(),
                        true,
                        true,
                    ))
                    .child(
                        div()
                            .w(px(132.0))
                            .truncate()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .text_color(if selected {
                                c(PATYNA_ACCENT)
                            } else {
                                c(PATYNA_TEXT_PRIMARY)
                            })
                            .child(opp_name.clone()),
                    )
                    .child(
                        div()
                            .w(px(124.0))
                            .font_family(FONT_MONO)
                            .text_size(px(11.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(suggested_label),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .w(px(62.0))
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .text_color(patyna_wr_tone(m.win_rate))
                            .child(fmt_pct(m.win_rate)),
                    )
                    .child(
                        div()
                            .w(px(52.0))
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(delta_col)
                            .child(format!("{:+.1}", m.delta)),
                    )
                    .child(self.bv_wr_meter(m.win_rate))
                    .child(
                        div()
                            .w(px(64.0))
                            .text_right()
                            .font_family(FONT_MONO)
                            .text_size(px(11.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(fmt_int(m.matches)),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("bv-matchup-open-{}", opp_id.0)))
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_champion(opp_id, role_for_open, None, cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-arrow-up-right.svg")
                                    .size(px(14.0))
                                    .text_color(c(PATYNA_TEXT_SECONDARY)),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .child(self.bv_section_head("Lane matchups", Some(search_field.into_any_element())))
            .child(sort_bar)
            .child(rows)
            .into_any_element()
    }
}
