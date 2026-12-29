//! Stage 2.3 — Augments View: 1:1 port of `AugmentsView.tsx` + `.ds-mast` / `.ds-sheet`
//! from `shell.css` (Obsidian Dither). Includes champion filter picker, rarity filter,
//! search, ARAM Mayhem detected roll 3-card spotlight (cleared on LCU disconnect),
//! and the full augment tier list with tooltips.

use diff_graphics::ImageLookup;
use diff_types::{AugmentRarity, AugmentVerdict};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0,
    SURFACE_1, SURFACE_2, SURFACE_3, TEXT_LOW, TEXT_PRIMARY, TEXT_SECONDARY, border_high,
    border_line, c, c_alpha, game_icon, tooltip_card, view_masthead, white_a,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, div, px, svg};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;

use crate::data::{fmt_pct, strip_html};
use crate::models::PaletteMode;
use crate::shell::DiffDesktopShell;

fn augment_wr_color(wr: f32) -> u32 {
    if wr >= 51.5 {
        0x73b5ff
    } else if wr < 49.5 {
        0xf87171
    } else {
        0xe4e4e7
    }
}

impl DiffDesktopShell {
    fn augment_icon_box(
        &self,
        info: Option<&diff_types::AugmentInfo>,
        r_hex: u32,
        size: f32,
    ) -> AnyElement {
        let icon_url = info.map(|a| a.icon_url.as_str()).unwrap_or("");
        let glyph: AnyElement = match self
            .image_cache
            .get_or_request_uncropped(icon_url, &self.rt)
        {
            ImageLookup::Ready(img) => gpui::img(img)
                .w(px(size - 8.0))
                .h(px(size - 8.0))
                .object_fit(gpui::ObjectFit::Contain)
                .into_any_element(),
            _ => svg()
                .path("diff/icon-sparkles.svg")
                .size(px(size * 0.4))
                .text_color(c(r_hex))
                .into_any_element(),
        };
        div()
            .flex_shrink_0()
            .w(px(size))
            .h(px(size))
            .rounded(px(10.0))
            .border_1()
            .border_color(c_alpha(r_hex, 0.28))
            .bg(c_alpha(r_hex, 0.08))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph)
            .into_any_element()
    }

    pub fn render_augments_screen(&self, vp_w: f32, cx: &mut Context<Self>) -> AnyElement {
        let selected_champ = self
            .augments
            .champion_filter
            .and_then(|id| self.catalog.champions.get(&id));
        let detected_cards = self.augments.detected_cards();
        let filtered = self.augments.filtered_recs(&self.catalog);
        let has_search = !self.augments.search.is_empty();

        // ── Masthead controls: `.ds-mini` champion filter + optional clear ──
        let mut masthead_controls: Vec<AnyElement> = vec![
            div()
                .id("aug-champ-filter-btn")
                .h(px(33.0))
                .px(px(11.0))
                .rounded(px(7.0))
                .bg(c(SURFACE_2))
                .border_1()
                .border_color(border_high())
                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.22)))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(7.0))
                .text_size(px(12.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(c(TEXT_PRIMARY))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_palette(PaletteMode::AugmentChampionFilter, window, cx);
                }))
                .child(match selected_champ {
                    Some(ch) => game_icon(
                        &self.image_cache,
                        &self.rt,
                        Some(&ch.icon_url),
                        &ch.name,
                        20.0,
                        4.0,
                        c_alpha(0xffffff, 0.0),
                        true,
                        true,
                    ),
                    None => svg()
                        .path("diff/icon-plus.svg")
                        .size(px(14.0))
                        .text_color(c(TEXT_PRIMARY))
                        .into_any_element(),
                })
                .child(
                    div().child(
                        selected_champ
                            .map(|c| c.name.clone())
                            .unwrap_or_else(|| "Filter by champion".into()),
                    ),
                )
                .child(
                    svg()
                        .path("diff/icon-chevron-down.svg")
                        .size(px(14.0))
                        .text_color(c(TEXT_SECONDARY)),
                )
                .into_any_element(),
        ];

        if selected_champ.is_some() {
            masthead_controls.push(
                div()
                    .id("aug-champ-clear-btn")
                    .h(px(33.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(c(SURFACE_2))
                    .border_1()
                    .border_color(border_high())
                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.22)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.augments.champion_filter = None;
                        this.load_augment_tier_list(None, cx);
                    }))
                    .child(
                        svg()
                            .path("diff/icon-x.svg")
                            .size(px(14.0))
                            .text_color(c(TEXT_PRIMARY)),
                    )
                    .into_any_element(),
            );
        }

        // ── Toolbar: rarity segmented control + search field ──
        let rarity_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .bg(c(SURFACE_1))
            .border_1()
            .border_color(border_line())
            .children(
                [
                    (None, "All"),
                    (Some(AugmentRarity::Prismatic), "Prismatic"),
                    (Some(AugmentRarity::Gold), "Gold"),
                    (Some(AugmentRarity::Silver), "Silver"),
                ]
                .into_iter()
                .map(|(rar, label)| {
                    let active = self.augments.rarity == rar;
                    div()
                        .id(SharedString::from(format!("aug-rar-{label}")))
                        .h(px(27.0))
                        .px(px(11.0))
                        .rounded(px(5.0))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .text_size(px(12.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .when(active, |el| {
                            el.bg(c(SURFACE_3))
                                .text_color(c(TEXT_PRIMARY))
                                .border_1()
                                .border_color(border_line())
                        })
                        .when(!active, |el| {
                            el.text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(0xffffff)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.augments.rarity = rar;
                            cx.notify();
                        }))
                        .child(label)
                }),
            );

        let search_field = div()
            .h(px(33.0))
            .w(px(256.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .bg(c(SURFACE_1))
            .border_1()
            .border_color(border_line())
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
                div().flex_1().min_w_0().child(
                    Input::new(&self.augments_search_input)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .h(px(27.0)),
                ),
            )
            .when(has_search, |el| {
                el.child(
                    div()
                        .id("aug-search-clear")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.augments.search.clear();
                            this.augments_search_input.update(cx, |s, cx| {
                                s.set_value("", window, cx);
                            });
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-x.svg")
                                .size(px(14.0))
                                .text_color(c(TEXT_LOW)),
                        ),
                )
            });

        // ── Detected in-game roll spotlight ──
        let detected_section: Option<AnyElement> = if detected_cards.is_empty() {
            None
        } else {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(16.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("Detected roll"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("ARAM Mayhem"),
                            ),
                    )
                    .child(div().grid().grid_cols(3).gap(px(12.0)).children(
                        detected_cards.into_iter().map(|(rec, is_best)| {
                            let info = self.catalog.augments.get(&rec.augment_id);
                            let name = info
                                .map(|a| a.name.clone())
                                .unwrap_or_else(|| format!("Augment #{}", rec.augment_id.0));
                            let (v_lbl, v_col) = if is_best {
                                ("Best Pick", c(ACCENT_EMERALD))
                            } else if rec.verdict == Some(AugmentVerdict::Reroll) {
                                ("Reroll", c(ACCENT_RED))
                            } else {
                                ("Pickable", c(0x73b5ff))
                            };
                            let r_hex = diff_ui::rarity_hex(rec.rarity);
                            let r_name = format!("{:?}", rec.rarity);
                            div()
                                .p(px(16.0))
                                .rounded(px(12.0))
                                .border_1()
                                .when(is_best, |d| {
                                    d.bg(c_alpha(ACCENT_EMERALD, 0.06))
                                        .border_color(c_alpha(ACCENT_EMERALD, 0.35))
                                })
                                .when(!is_best, |d| d.bg(c(SURFACE_1)).border_color(border_line()))
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .font_family(FONT_SANS)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(12.0))
                                                .text_color(v_col)
                                                .child(v_lbl),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_MONO)
                                                .text_size(px(11.5))
                                                .text_color(c(TEXT_SECONDARY))
                                                .child(format!(
                                                    "{:+.1}pp · {}",
                                                    rec.delta_pp,
                                                    fmt_pct(rec.win_rate)
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(12.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(12.0))
                                        .child(self.augment_icon_box(info, r_hex, 40.0))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .truncate()
                                                        .font_family(FONT_SANS)
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_size(px(13.0))
                                                        .text_color(c(TEXT_PRIMARY))
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .font_weight(gpui::FontWeight::MEDIUM)
                                                        .text_color(c(r_hex))
                                                        .child(format!(
                                                            "{} · Tier {}",
                                                            r_name,
                                                            crate::data::tier_label(rec.tier)
                                                        )),
                                                ),
                                        ),
                                )
                        }),
                    ))
                    .into_any_element(),
            )
        };

        // ── Augment list rows (flat divide-y list, `.ds-sheet` width 1220) ──
        let list_el: AnyElement = if filtered.is_empty() {
            div()
                .py(px(56.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .text_size(px(12.5))
                .text_color(c(TEXT_SECONDARY))
                .child("No matching augments")
                .when(!self.augments.loading, |el| {
                    el.child(
                        div()
                            .id("aug-clear-filters")
                            .h(px(33.0))
                            .px(px(11.0))
                            .rounded(px(7.0))
                            .bg(c(SURFACE_2))
                            .border_1()
                            .border_color(border_high())
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(TEXT_PRIMARY))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.augments.search.clear();
                                this.augments.rarity = None;
                                this.augments_search_input.update(cx, |s, cx| {
                                    s.set_value("", window, cx);
                                });
                                cx.notify();
                            }))
                            .child("Clear filters"),
                    )
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .children(filtered.into_iter().take(120).enumerate().map(|(i, rec)| {
                    let info = self.catalog.augments.get(&rec.augment_id);
                    let name = info
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| format!("Augment #{}", rec.augment_id.0));
                    let desc = info
                        .map(|a| strip_html(&a.description))
                        .filter(|s| !s.is_empty());
                    let r_hex = diff_ui::rarity_hex(rec.rarity);
                    let r_name = format!("{:?}", rec.rarity);
                    let is_detected = self.augments.detected_options.contains(&rec.augment_id);
                    let tip_name = name.clone();
                    let tip_sub = format!(
                        "{:?} · Tier {} · {} WR",
                        rec.rarity,
                        crate::data::tier_label(rec.tier),
                        fmt_pct(rec.win_rate)
                    );
                    let tip_desc = desc.clone();
                    let tip_icon = info.and_then(|a| {
                        match self
                            .image_cache
                            .get_or_request_uncropped(&a.icon_url, &self.rt)
                        {
                            ImageLookup::Ready(im) => Some(im),
                            _ => None,
                        }
                    });
                    let delta = rec.delta_pp;
                    let note = rec
                        .synergy_note
                        .clone()
                        .or(desc)
                        .unwrap_or_else(|| "—".into());

                    div()
                        .id(SharedString::from(format!(
                            "aug-row-{i}-{}",
                            rec.augment_id.0
                        )))
                        .px(px(10.0))
                        .py(px(14.0))
                        .when(i > 0, |el| el.border_t_1().border_color(white_a(0.055)))
                        .when(is_detected, |el| {
                            el.rounded(px(8.0)).bg(c_alpha(ACCENT_GOLD, 0.10))
                        })
                        .hover(|s| s.bg(white_a(0.025)))
                        .tooltip(move |window, cx| {
                            let n = tip_name.clone();
                            let s = tip_sub.clone();
                            let d = tip_desc.clone();
                            let ic = tip_icon.clone();
                            Tooltip::element(move |_, _| {
                                tooltip_card(n.clone(), Some(s.clone()), d.clone(), ic.clone())
                            })
                            .build(window, cx)
                        })
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .child(self.augment_icon_box(info, r_hex, 40.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_baseline()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .font_family(FONT_SANS)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(13.5))
                                                .text_color(c(TEXT_PRIMARY))
                                                .child(name),
                                        )
                                        .child(
                                            div()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(11.0))
                                                .text_color(c(r_hex))
                                                .child(r_name),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(4.0))
                                                .border_1()
                                                .border_color(white_a(0.09))
                                                .bg(white_a(0.04))
                                                .font_family(FONT_MONO)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(10.0))
                                                .text_color(c(0xd4d4d8))
                                                .child(crate::data::tier_label(rec.tier)),
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(4.0))
                                        .text_size(px(12.0))
                                        .line_height(px(19.0))
                                        .text_color(c(TEXT_SECONDARY))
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
                                        .text_color(c(augment_wr_color(rec.win_rate)))
                                        .child(fmt_pct(rec.win_rate)),
                                )
                                .child(
                                    div()
                                        .mt(px(2.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_size(px(11.0))
                                        .text_color(if delta >= 0.0 {
                                            c(ACCENT_EMERALD)
                                        } else {
                                            c(ACCENT_RED)
                                        })
                                        .child(format!("{:+.1}pp", delta)),
                                )
                                .child(
                                    div()
                                        .mt(px(2.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_size(px(10.5))
                                        .text_color(c(TEXT_SECONDARY))
                                        .child(format!("{} pick", fmt_pct(rec.pick_rate))),
                                ),
                        )
                }))
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .child(view_masthead(
                "Augments",
                Some(&self.catalog.patch),
                self.scene.rift.clone(),
                vp_w,
                masthead_controls,
            ))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("augments-scroll-region")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.augments_scroll)
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(1220.0))
                                    .mx_auto()
                                    .px(px((vp_w * 0.02).clamp(16.0, 26.0)))
                                    .pt(px(18.0))
                                    .pb(px(28.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(12.0))
                                            .mb(px(16.0))
                                            .child(rarity_tabs)
                                            .child(search_field),
                                    )
                                    .when_some(detected_section, |el, sec| {
                                        el.child(div().mb(px(24.0)).child(sec))
                                    })
                                    .child(list_el),
                            ),
                    )
                    .child(Scrollbar::vertical(&self.augments_scroll)),
            )
            .into_any_element()
    }
}
