use super::*;

impl DiffDesktopShell {
    pub(super) fn bv_render_augments_tab(&self, build: &ChampionBuild) -> AnyElement {
        let mut container = div()
            .flex()
            .flex_col()
            .px(px(18.0))
            .pb(px(18.0))
            .pt(px(6.0));
        if build.augments.is_empty() {
            return container
                .child(
                    div()
                        .py(px(40.0))
                        .flex()
                        .justify_center()
                        .text_size(px(12.5))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child("No augment recommendations available for this mode."),
                )
                .into_any_element();
        }

        for (rarity, label, r_bg) in [
            (diff_types::AugmentRarity::Prismatic, "Prismatic", 0xD7A2FF),
            (diff_types::AugmentRarity::Gold, "Gold", PATYNA_TIER_S_PLUS),
            (diff_types::AugmentRarity::Silver, "Silver", PATYNA_TEXT_NUM),
        ] {
            let recs: Vec<_> = build
                .augments
                .iter()
                .filter(|rec| rec.rarity == rarity)
                .collect();
            if recs.is_empty() {
                continue;
            }
            container = container.child(
                div()
                    .mt(px(14.0))
                    .mb(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(c(r_bg)))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(14.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(label),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(format!("Top {}", recs.len())),
                    ),
            );
            container = container.child(div().grid().grid_cols(2).gap(px(10.0)).children(
                recs.into_iter().map(|aug| {
                    let info = self.catalog.augments.get(&aug.augment_id);
                    let name = info
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| format!("#{}", aug.augment_id.0));
                    let tlabel = tier_label(aug.tier);
                    let tcolor = patyna_tier_hex(aug.tier);
                    let note = aug
                        .synergy_note
                        .clone()
                        .unwrap_or_else(|| format!("{tlabel} · {} games", fmt_int(aug.games)));
                    div()
                        .p(px(12.0))
                        .rounded(px(6.0))
                        .bg(c(PATYNA_RAISED))
                        .hover(|s| s.bg(c(PATYNA_SURFACE)))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            info.map(|a| a.icon_url.as_str()),
                            &name,
                            36.0,
                            6.0,
                            patyna_border(),
                            false,
                            true,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .child(
                                            div()
                                                .truncate()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(13.0))
                                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .px(px(5.0))
                                                .py(px(1.0))
                                                .rounded(px(4.0))
                                                .bg(c_alpha(tcolor, 0.14))
                                                .font_family(FONT_MONO)
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_size(px(9.5))
                                                .text_color(c(tcolor))
                                                .child(tlabel),
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(2.0))
                                        .truncate()
                                        .text_size(px(11.5))
                                        .text_color(c(PATYNA_TEXT_SECONDARY))
                                        .child(note),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_col()
                                .items_end()
                                .font_family(FONT_MONO)
                                .child(
                                    div()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(13.0))
                                        .text_color(patyna_wr_tone(aug.win_rate))
                                        .child(fmt_pct(aug.win_rate)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(c(PATYNA_TEXT_NUM))
                                        .child(format!("{:.1}% pick", aug.pick_rate)),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(c(PATYNA_TEXT_SECONDARY))
                                        .child(format!("{} games", fmt_int(aug.games))),
                                ),
                        )
                }),
            ));
        }

        container.into_any_element()
    }
}
