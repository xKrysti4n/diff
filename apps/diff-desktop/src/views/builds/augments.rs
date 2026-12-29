use super::*;

impl DiffDesktopShell {
    pub(super) fn bv_render_augments_tab(&self, build: &ChampionBuild) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .pt(px(4.0))
            .child(self.bv_section_head("Recommended Augments", None))
            .child(
                div()
                    .mt(px(10.0))
                    .grid()
                    .grid_cols(2)
                    .gap(px(10.0))
                    .children(build.augments.iter().map(|aug| {
                        let info = self.catalog.augments.get(&aug.augment_id);
                        let name = info
                            .map(|a| a.name.clone())
                            .unwrap_or_else(|| format!("#{}", aug.augment_id.0));
                        let rarity = info.map(|a| a.rarity);
                        let (r_bg, r_hex) = match rarity {
                            Some(diff_types::AugmentRarity::Prismatic) => (0xc084fc, 0xd8b4fe),
                            Some(diff_types::AugmentRarity::Gold) => (0xe6b968, 0xe6b968),
                            _ => (0xffffff, 0xb4b4be),
                        };
                        div()
                            .p(px(12.0))
                            .rounded(px(12.0))
                            .border_1()
                            .border_color(white_a(0.08))
                            .bg(c(SURFACE_1))
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                info.map(|a| a.icon_url.as_str()),
                                &name,
                                36.0,
                                8.0,
                                white_a(0.15),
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
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_size(px(13.0))
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child(name),
                                            )
                                            .when_some(rarity, |el, r| {
                                                let label = format!("{r:?}").to_lowercase();
                                                el.child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(4.0))
                                                        .border_1()
                                                        .border_color(c_alpha(r_bg, 0.25))
                                                        .bg(c_alpha(r_bg, 0.12))
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(9.5))
                                                        .text_color(c(r_hex))
                                                        .child(label),
                                                )
                                            }),
                                    )
                                    .when_some(aug.synergy_note.clone(), |el, note| {
                                        el.child(
                                            div()
                                                .mt(px(2.0))
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(c(TEXT_LOW))
                                                .child(note),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_end()
                                    .font_family(FONT_MONO)
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(13.0))
                                            .text_color(c(0x60a5fa))
                                            .child(fmt_pct(aug.win_rate)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.0))
                                            .text_color(c(TEXT_LOW))
                                            .child(format!("{} games", fmt_int(aug.games))),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }
}
