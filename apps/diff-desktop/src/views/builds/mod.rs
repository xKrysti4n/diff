//! Champion "Builds" view â€” 1:1 port of `ChampionView.tsx` + `champion.css`
//! (`.bv-stage` / `.bv-app` / `.bv-center`: dithered hero header, 3-tab build deck,
//! interactive rune trees + shards, item path, 18-level skill order, items / matchups /
//! augments tabs, mode & lane-duel dialogs and 13-region widescreen scenery).

mod augments;
mod items;
mod matchups;
mod overview;

use diff_graphics::{ImageLookup, accent_dither_overlay_image, masthead_dither_grain_image};
use diff_types::{ChampionBuild, GameMode, ItemId, MatchupEntry, RuneId, RuneInfo, SkillKey};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0,
    SURFACE_1, SURFACE_2, SURFACE_3, TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, c,
    c_alpha, game_icon, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, MouseButton, SharedString, div, img, linear_color_stop, linear_gradient,
    px, relative, svg,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;

use crate::data::{fmt_int, fmt_pct, mode_icon_path, mode_label, role_icon_path, role_label};
use crate::models::{
    ChampionTab, MatchupSort, SHARD_ROWS, build_item_sets_for_size, compute_skill_priority,
    filter_and_sort_matchups, split_rune_style_rows,
};
use crate::shell::DiffDesktopShell;

mod model;

use crate::views::shared::{
    cdragon_style_icon_url as style_icon_url, fmt_compact_games as fmt_compact_games_count,
    normalize_ddragon_patch, rune_style_meta as style_meta,
};
use model::{BuildChoice, build_choices, item_route};

impl DiffDesktopShell {
    fn bv_item_icon(&self, id: ItemId, size: f32, radius: f32, related: bool) -> AnyElement {
        let info = self.catalog.items.get(&id);
        let border = if related {
            c(ACCENT_EMERALD)
        } else {
            white_a(0.15)
        };
        game_icon(
            &self.image_cache,
            &self.rt,
            info.map(|i| i.icon_url.as_str()),
            &info
                .map(|i| i.name.clone())
                .unwrap_or_else(|| format!("#{}", id.0)),
            size,
            radius,
            border,
            true,
            true,
        )
    }

    fn bv_rune_button(
        &self,
        rune: &RuneInfo,
        size: f32,
        selected: bool,
        ring_hex: u32,
    ) -> AnyElement {
        let icon = game_icon(
            &self.image_cache,
            &self.rt,
            Some(&rune.icon_url),
            &rune.name,
            size,
            size / 2.0,
            if selected { c(ring_hex) } else { white_a(0.05) },
            false,
            true,
        );
        div()
            .relative()
            .opacity(if selected { 1.0 } else { 0.45 })
            .child(icon)
            .when(selected, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(-3.0))
                        .left(px(size / 2.0 - 2.5))
                        .w(px(5.0))
                        .h(px(5.0))
                        .rounded_full()
                        .bg(c(ring_hex)),
                )
            })
            .into_any_element()
    }

    fn bv_style_icon(&self, style_id: u32, size: f32) -> AnyElement {
        let url = style_icon_url(style_id);
        let (_, hex, _) = style_meta(style_id);
        match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
            ImageLookup::Ready(render_img) => img(render_img)
                .w(px(size))
                .h(px(size))
                .object_fit(gpui::ObjectFit::Contain)
                .into_any_element(),
            _ => div()
                .w(px(size))
                .h(px(size))
                .rounded(px(4.0))
                .bg(c_alpha(hex, 0.25))
                .into_any_element(),
        }
    }

    fn bv_section_head(&self, title: &str, right: Option<AnyElement>) -> AnyElement {
        div()
            .min_h(px(21.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(17.0))
                    .text_color(c(TEXT_PRIMARY))
                    .child(title.to_string()),
            )
            .when_some(right, |el, r| el.child(r))
            .into_any_element()
    }

    pub fn render_champion_screen(&mut self, vp_w: f32, cx: &mut Context<Self>) -> AnyElement {
        let cur = self.nav.current();
        let cid = cur.champion_id;
        let champ = self.catalog.champions.get(&cid).cloned();
        let name = champ
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("Champion #{}", cid.0));
        let title = champ.as_ref().map(|c| c.title.clone()).unwrap_or_default();
        let key = champ.as_ref().map(|c| c.key.clone());
        let profile = diff_graphics::champion_region_profile(
            key.as_deref(),
            champ.as_ref().map(|c| c.tags.as_slice()).unwrap_or(&[]),
        );
        let accent = profile.accent_hex;
        let icon_url = champ.as_ref().map(|c| c.icon_url.clone());

        // Widescreen 13-region scenery (container query >= 1390px)
        let show_valleys = vp_w >= 1390.0;
        let center_max = 1260.0f32;
        let center_w = if show_valleys {
            (vp_w * 0.71).clamp(1090.0, 1260.0)
        } else {
            vp_w.min(center_max)
        };
        let gutter = ((vp_w - center_w) * 0.5).max(0.0);
        let valleys = if show_valleys && gutter > 16.0 {
            Some(self.ensure_region_valleys(profile.region))
        } else {
            None
        };

        let splash_img = self.catalog.champion_splash_url(cid).and_then(|url| {
            match self.image_cache.get_or_request_dithered_splash(
                &url,
                profile.region,
                profile.cross,
                key.clone(),
                &self.rt,
            ) {
                ImageLookup::Ready(im) => Some(im),
                _ => None,
            }
        });

        let build = self.champ_build.clone();
        let is_loading = self.champ_loading || build.is_none();
        let is_pinned = self.config.favorite_champions.contains(&cid);
        let is_ranked = self.mode == GameMode::RankedSolo;
        let mode = self.mode;
        let active_role = build.as_ref().and_then(|b| b.role).or(cur.role);

        // Responsive spacing tokens (container queries: <=1020px, <=876px)
        let pad = if vp_w <= 876.0 {
            16.0
        } else if vp_w <= 1020.0 {
            20.0
        } else {
            24.0
        };
        let gap = if vp_w <= 876.0 { 16.0 } else { 26.0 };
        let hero_h = if vp_w <= 876.0 {
            194.0
        } else if vp_w <= 1020.0 {
            204.0
        } else {
            222.0
        };
        let name_px = if vp_w <= 876.0 {
            33.0
        } else if vp_w <= 1020.0 {
            36.0
        } else {
            40.0
        };
        let content_w = center_w - pad * 2.0;
        let right_col_w = if vp_w <= 876.0 {
            (content_w - 264.0 - gap).max(100.0)
        } else if vp_w <= 1020.0 {
            (content_w - 300.0 - gap).max(100.0)
        } else {
            ((content_w - gap) * 1.65 / 2.51).max(100.0)
        };

        let choice_list = build.as_ref().map(build_choices).unwrap_or_default();
        let selected_choice_idx = if self.champ_selected_core_idx < choice_list.len() {
            self.champ_selected_core_idx
        } else {
            0
        };
        let active_choice = choice_list.get(selected_choice_idx);

        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .flex()
            .justify_center();

        if let Some((west, east)) = valleys {
            root = root
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(gutter))
                        .overflow_hidden()
                        .child(img(west).size_full().object_fit(gpui::ObjectFit::Cover)),
                )
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .bottom_0()
                        .w(px(gutter))
                        .overflow_hidden()
                        .child(img(east).size_full().object_fit(gpui::ObjectFit::Cover)),
                );
        }

        // â”€â”€ Hero header â”€â”€
        let hero = {
            let mut hero = div()
                .relative()
                .h(px(hero_h))
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .justify_between()
                .px(px(pad))
                .pt(px(if vp_w <= 1020.0 { 17.0 } else { 21.0 }))
                .pb(px(if vp_w <= 1020.0 { 20.0 } else { 24.0 }));

            let splash_w = center_w * 0.76;
            // `.bv-hero::before`: 4x4 px faded dot-matrix grain on left side of hero
            hero = hero.child(
                div().absolute().inset_0().overflow_hidden().child(
                    img(masthead_dither_grain_image())
                        .w(px(640.0))
                        .h_full()
                        .object_fit(gpui::ObjectFit::Cover),
                ),
            );
            if let Some(sp) = splash_img.clone() {
                hero = hero
                    .child(
                        img(sp)
                            .absolute()
                            .top_0()
                            .right_0()
                            .w(px(splash_w))
                            .h(px(hero_h))
                            .object_fit(gpui::ObjectFit::Fill),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h(px(hero_h))
                            .w(px(splash_w))
                            .bg(linear_gradient(
                                90.0,
                                linear_color_stop(c(SURFACE_0), 0.0),
                                linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.46),
                            )),
                    );
            }

            let back_btn = div()
                .id("champ-back-btn")
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(c_alpha(SURFACE_2, 0.82))
                .border_1()
                .border_color(white_a(0.085))
                .flex()
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .text_color(c(TEXT_PRIMARY))
                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.15)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(crate::models::AppTab::TierList, None, None, cx);
                }))
                .child(
                    svg()
                        .path("diff/icon-arrow-left.svg")
                        .size(px(14.0))
                        .text_color(c(TEXT_PRIMARY)),
                )
                .child("Tier List");

            let mode_btn = div()
                .id("champ-mode-btn")
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .bg(c_alpha(SURFACE_2, 0.82))
                .border_1()
                .border_color(white_a(0.085))
                .flex()
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .text_color(c(TEXT_PRIMARY))
                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.15)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.champ_mode_menu_open = !this.champ_mode_menu_open;
                    cx.notify();
                }))
                .child(
                    svg()
                        .path(mode_icon_path(mode))
                        .size(px(14.0))
                        .text_color(c(TEXT_PRIMARY)),
                )
                .child(mode_label(mode))
                .child(
                    svg()
                        .path("diff/icon-chevron-down.svg")
                        .size(px(14.0))
                        .text_color(c(TEXT_SECONDARY)),
                );

            let mut topbar = div()
                .relative()
                .flex()
                .items_center()
                .gap(px(12.0))
                .text_size(px(12.0))
                .child(back_btn)
                .child(mode_btn);

            if is_ranked {
                topbar = topbar.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(0xd4d4d8))
                        .child(
                            svg()
                                .path("diff/crest-emerald.svg")
                                .size(px(21.0))
                                .text_color(c(0x34d399)),
                        )
                        .child("Emerald+"),
                );
            }
            let build_patch = build
                .as_ref()
                .map(|b| b.patch.clone())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| self.catalog.patch.clone());
            topbar = topbar
                .child(
                    div()
                        .border_l_1()
                        .border_color(white_a(0.15))
                        .pl(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(11.5))
                        .text_color(c(TEXT_SECONDARY))
                        .child("Patch")
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(c(TEXT_PRIMARY))
                                .child(build_patch),
                        ),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(2.0))
                        .rounded(px(999.0))
                        .bg(c_alpha(SURFACE_1, 0.72))
                        .border_1()
                        .border_color(c_alpha(accent, 0.46))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(11.0))
                        .text_color(c(accent))
                        .child(profile.region.name()),
                );

            let portrait_size = if vp_w <= 1020.0 { 60.0 } else { 66.0 };
            let mut identity_row = div().relative().flex().items_center().gap(px(12.0)).child(
                div()
                    .id("champ-identity")
                    .flex()
                    .items_center()
                    .gap(px(17.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_palette(crate::models::PaletteMode::Find, window, cx);
                    }))
                    .child(game_icon(
                        &self.image_cache,
                        &self.rt,
                        icon_url.as_deref(),
                        &name,
                        portrait_size,
                        12.0,
                        c_alpha(accent, 0.46),
                        true,
                        true,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(name_px))
                                    .line_height(px(name_px))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(name.clone())
                                    .child(
                                        svg()
                                            .path("diff/icon-chevron-down.svg")
                                            .size(px(20.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            )
                            .child(
                                div()
                                    .mt(px(7.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c(TEXT_SECONDARY))
                                    .when(is_ranked && active_role.is_some(), |el| {
                                        let r = active_role.unwrap();
                                        el.child(
                                            svg()
                                                .path(role_icon_path(r))
                                                .size(px(16.0))
                                                .text_color(c(TEXT_PRIMARY)),
                                        )
                                        .child(role_label(r))
                                    })
                                    .when(!(is_ranked && active_role.is_some()), |el| {
                                        el.child(
                                            svg()
                                                .path(mode_icon_path(mode))
                                                .size(px(14.0))
                                                .text_color(c(TEXT_PRIMARY)),
                                        )
                                        .child(mode_label(mode))
                                    })
                                    .when(!title.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .w(px(3.0))
                                                .h(px(3.0))
                                                .rounded_full()
                                                .bg(c(TEXT_LOW)),
                                        )
                                        .child(title.clone())
                                    }),
                            ),
                    ),
            );
            identity_row = identity_row.child(
                div()
                    .id("champ-pin-btn")
                    .w(px(32.0))
                    .h(px(32.0))
                    .rounded(px(8.0))
                    .border_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(is_pinned, |el| {
                        el.border_color(c_alpha(accent, 0.46))
                            .bg(c_alpha(accent, 0.09))
                            .text_color(c(accent))
                    })
                    .when(!is_pinned, |el| {
                        el.border_color(white_a(0.10))
                            .bg(c_alpha(SURFACE_2, 0.8))
                            .text_color(c(TEXT_SECONDARY))
                            .hover(|s| s.border_color(white_a(0.25)).text_color(c(0xffffff)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_pin_champion(cid, cx);
                    }))
                    .child(
                        svg()
                            .path(if is_pinned {
                                "diff/icon-pin-off.svg"
                            } else {
                                "diff/icon-pin.svg"
                            })
                            .size(px(16.0))
                            .text_color(if is_pinned {
                                c(accent)
                            } else {
                                c(TEXT_SECONDARY)
                            }),
                    ),
            );

            let display_wr = active_choice
                .map(|c| c.win_rate)
                .or_else(|| build.as_ref().map(|b| b.win_rate))
                .unwrap_or(50.0);
            let total_games = build.as_ref().map(|b| b.analytics.total_games).unwrap_or(0);

            let stat_col = |value: String, label: &'static str, color: gpui::Hsla, first: bool| {
                div()
                    .when(!first, |el| {
                        el.border_l_1().border_color(white_a(0.15)).pl(px(21.0))
                    })
                    .when(first, |el| el.pr(px(21.0)))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(20.0))
                            .line_height(px(22.0))
                            .text_color(color)
                            .child(value),
                    )
                    .child(
                        div()
                            .mt(px(4.0))
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(c(TEXT_SECONDARY))
                            .child(label),
                    )
            };

            let stats = div()
                .relative()
                .flex()
                .items_center()
                .child(stat_col(fmt_pct(display_wr), "Win rate", c(accent), true))
                .child(stat_col(
                    fmt_pct(build.as_ref().map(|b| b.pick_rate).unwrap_or(f32::NAN)),
                    "Pick rate",
                    c(TEXT_PRIMARY),
                    false,
                ))
                .child(stat_col(
                    if total_games > 0 {
                        fmt_int(total_games)
                    } else {
                        "â€”".into()
                    },
                    "Matches",
                    c(TEXT_PRIMARY),
                    false,
                ));

            hero.child(topbar).child(identity_row).child(stats)
        };

        // â”€â”€ Nav bar â”€â”€
        let has_augments = build.as_ref().is_some_and(|b| !b.augments.is_empty());
        let mut tab_list: Vec<(ChampionTab, &'static str, &'static str)> = vec![
            (ChampionTab::Overview, "Overview", "diff/icon-layers.svg"),
            (ChampionTab::Items, "Items", "diff/icon-box.svg"),
        ];
        if is_ranked {
            tab_list.push((ChampionTab::Matchups, "Matchups", "diff/icon-swords.svg"));
        }
        if has_augments {
            tab_list.push((ChampionTab::Augments, "Augments", "diff/icon-sparkles.svg"));
        }
        let cur_tab = if (!is_ranked && self.champ_tab == ChampionTab::Matchups)
            || (!has_augments && self.champ_tab == ChampionTab::Augments)
        {
            ChampionTab::Overview
        } else {
            self.champ_tab
        };

        let tabs_el =
            div()
                .flex()
                .items_center()
                .gap(px(24.0))
                .h_full()
                .children(tab_list.into_iter().map(|(tab, label, icon)| {
                    let active = cur_tab == tab;
                    div()
                        .id(SharedString::from(format!("bv-tab-{label}")))
                        .relative()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_pointer()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(13.0))
                        .when(active, |el| el.text_color(c(TEXT_PRIMARY)))
                        .when(!active, |el| {
                            el.text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.champ_tab = tab;
                            this.champ_duel_matchup = None;
                            cx.notify();
                        }))
                        .child(svg().path(icon).size(px(16.0)).text_color(if active {
                            c(accent)
                        } else {
                            c(TEXT_SECONDARY)
                        }))
                        .child(label)
                        .when(active, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom(px(-1.0))
                                    .h(px(2.0))
                                    .bg(c(accent)),
                            )
                        })
                }));

        let mut actions_el = div().flex().items_center().gap(px(10.0));
        if let Some(b) = build.as_ref() {
            // Summoner spell pair button (.bv-spells)
            let mut spells_btn = div()
                .id("bv-spells-btn")
                .flex()
                .items_center()
                .gap(px(5.0))
                .h(px(36.0))
                .px(px(7.0))
                .rounded(px(9.0))
                .bg(c(SURFACE_1))
                .border_1()
                .border_color(white_a(0.085))
                .cursor_pointer()
                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.15)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.import_active_champion_spells(cx);
                    }),
                );
            for (idx, sid) in b.summoner_spells.iter().enumerate() {
                let sp = self.catalog.summoner_spells.get(sid);
                let url = sp.map(|s| s.icon_url.as_str());
                let label = sp
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("Spell {}", sid.0));
                spells_btn = spells_btn.child(
                    div()
                        .relative()
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            url,
                            &label,
                            25.0,
                            5.0,
                            white_a(0.15),
                            true,
                            true,
                        ))
                        .child(
                            div()
                                .absolute()
                                .bottom(px(0.0))
                                .right(px(1.0))
                                .px(px(2.0))
                                .rounded(px(3.0))
                                .bg(c_alpha(SURFACE_0, 0.9))
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(9.0))
                                .text_color(c(TEXT_PRIMARY))
                                .child(if idx == 0 { "D" } else { "F" }),
                        ),
                );
            }
            actions_el = actions_el.child(spells_btn);

            let synced = self.champ_synced_runes;
            let importing = self.champ_importing_runes;
            let sync_btn = div()
                .id("bv-sync-btn")
                .h(px(36.0))
                .px(px(14.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(12.0))
                .when(synced, |el| {
                    el.bg(c(ACCENT_EMERALD)).text_color(c(SURFACE_0))
                })
                .when(!synced, |el| {
                    el.bg(c(TEXT_PRIMARY))
                        .text_color(c(SURFACE_0))
                        .hover(|s| s.bg(c(0xffffff)))
                })
                .when(importing, |el| el.opacity(0.7))
                .on_click(cx.listener(|this, _, _, cx| {
                    if !this.champ_importing_runes {
                        this.import_active_champion_runes(cx);
                    }
                }))
                .child(
                    svg()
                        .path(if synced {
                            "diff/icon-check.svg"
                        } else {
                            "diff/icon-download.svg"
                        })
                        .size(px(14.0))
                        .text_color(c(SURFACE_0)),
                )
                .child(if importing {
                    "Syncingâ€¦"
                } else if synced {
                    "Synced"
                } else {
                    "Sync runes"
                });
            actions_el = actions_el.child(sync_btn);
        }

        let nav = div()
            .relative()
            .h(px(60.0))
            .flex_shrink_0()
            .border_b_1()
            .border_color(white_a(0.085))
            .px(px(pad))
            .flex()
            .items_center()
            .justify_between()
            .child(tabs_el)
            .child(actions_el);

        // â”€â”€ Content area â”€â”€
        let content: AnyElement = if is_loading {
            div()
                .py(px(80.0))
                .flex()
                .justify_center()
                .text_size(px(12.0))
                .text_color(c(TEXT_MUTED))
                .child("Loading buildâ€¦")
                .into_any_element()
        } else {
            let build_ref = build.as_ref().unwrap();
            match cur_tab {
                ChampionTab::Overview => self.bv_render_overview(
                    overview::OverviewRenderCtx {
                        build: build_ref,
                        choices: &choice_list,
                        selected_idx: selected_choice_idx,
                        accent,
                        is_ranked,
                        champ_key: key.as_deref(),
                        gap,
                        right_col_w,
                    },
                    cx,
                ),
                ChampionTab::Items => self.bv_render_items_tab(
                    build_ref,
                    &choice_list,
                    selected_choice_idx,
                    &self.rt.clone(),
                    cx,
                ),
                ChampionTab::Matchups => {
                    self.bv_render_matchups_tab(build_ref, &self.rt.clone(), cx)
                }
                ChampionTab::Augments => self.bv_render_augments_tab(build_ref),
            }
        };

        let content_wrapper = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .px(px(pad))
            .pt(px(18.0))
            .pb(px(4.0))
            .child(content);

        let build_patch_footer = build
            .as_ref()
            .map(|b| b.patch.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| self.catalog.patch.clone());
        let footer = div()
            .relative()
            .mt(px(16.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(c(TEXT_LOW))
            .px(px(pad))
            .pt(px(14.0))
            .pb(px(16.0))
            .child(format!(
                "{name} Â· {}{} Â· Patch {build_patch_footer}",
                mode_label(mode),
                if is_ranked { " Â· Emerald+" } else { "" }
            ))
            .child(profile.region.name());

        let center_scroll = div()
            .relative()
            .h_full()
            .min_h_0()
            .when(show_valleys, |el| el.w(px(center_w)))
            .when(!show_valleys, |el| el.w(px(center_w)))
            .flex_shrink_0()
            .bg(c(SURFACE_0))
            .child(
                div()
                    .id("champ-scroll-region")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.champ_scroll)
                    .flex()
                    .flex_col()
                    .child(hero)
                    .child(nav)
                    .child(content_wrapper)
                    .child(footer),
            )
            .child(Scrollbar::vertical(&self.champ_scroll));

        root = root.child(center_scroll);

        // â”€â”€ Mode selector dialog â”€â”€
        if self.champ_mode_menu_open {
            let mut list = div().flex().flex_col().gap(px(4.0));
            for m in [
                GameMode::RankedSolo,
                GameMode::Aram,
                GameMode::AramMayhem,
                GameMode::Arena,
            ] {
                let active = mode == m;
                list = list.child(
                    div()
                        .id(SharedString::from(format!("bv-mode-{}", mode_label(m))))
                        .w_full()
                        .px(px(10.0))
                        .py(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .cursor_pointer()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(13.0))
                        .text_color(c(0xe4e4e7))
                        .hover(|s| s.bg(c(SURFACE_3)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.champ_mode_menu_open = false;
                            if this.mode != m {
                                this.mode = m;
                                let cur = this.nav.current();
                                let role = if m == GameMode::RankedSolo {
                                    cur.role
                                } else {
                                    None
                                };
                                this.load_champion_build(cur.champion_id, m, role, cx);
                            }
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path(mode_icon_path(m))
                                .size(px(16.0))
                                .text_color(c(TEXT_SECONDARY)),
                        )
                        .child(div().flex_1().child(mode_label(m)))
                        .child(if active {
                            svg()
                                .path("diff/icon-check.svg")
                                .size(px(16.0))
                                .text_color(c(accent))
                                .into_any_element()
                        } else {
                            svg()
                                .path("diff/icon-chevron-right.svg")
                                .size(px(16.0))
                                .text_color(c(0x71717a))
                                .into_any_element()
                        }),
                );
            }
            root = root.child(
                div()
                    .id("bv-mode-backdrop")
                    .absolute()
                    .inset_0()
                    .bg(c_alpha(0x09090b, 0.74))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(16.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.champ_mode_menu_open = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(px(425.0))
                            .max_w_full()
                            .p(px(20.0))
                            .rounded(px(12.0))
                            .border_1()
                            .border_color(white_a(0.15))
                            .bg(c(SURFACE_1))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mb(px(16.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(19.0))
                                            .text_color(c(0xffffff))
                                            .child("Game mode"),
                                    )
                                    .child(
                                        div()
                                            .id("bv-mode-close")
                                            .p(px(6.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.champ_mode_menu_open = false;
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path("diff/icon-x.svg")
                                                    .size(px(16.0))
                                                    .text_color(c(TEXT_SECONDARY)),
                                            ),
                                    ),
                            )
                            .child(list),
                    ),
            );
        }

        // â”€â”€ Lane matchup duel dialog â”€â”€
        if let Some(duel) = self.champ_duel_matchup.clone()
            && let Some(b) = build.as_ref()
        {
            let opp = self.catalog.champions.get(&duel.opponent_id).cloned();
            let opp_name = opp
                .as_ref()
                .map(|o| o.name.clone())
                .unwrap_or_else(|| format!("#{}", duel.opponent_id.0));
            let d = duel.delta;
            let d_col = if d >= 0.0 {
                c(ACCENT_EMERALD)
            } else {
                c(ACCENT_RED)
            };
            let opp_id = duel.opponent_id;
            let role_for_open = b.role.or(active_role);
            let opp_icon = opp.as_ref().map(|o| o.icon_url.clone());
            let stat = |label: &'static str, value: String, color: gpui::Hsla| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(label),
                    )
                    .child(
                        div()
                            .mt(px(2.0))
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(16.0))
                            .text_color(color)
                            .child(value),
                    )
            };
            root = root.child(
                div()
                    .id("bv-duel-backdrop")
                    .absolute()
                    .inset_0()
                    .bg(c_alpha(0x09090b, 0.74))
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(16.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.champ_duel_matchup = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .w(px(425.0))
                            .max_w_full()
                            .p(px(20.0))
                            .rounded(px(12.0))
                            .border_1()
                            .border_color(white_a(0.15))
                            .bg(c(SURFACE_1))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mb(px(16.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(19.0))
                                            .text_color(c(0xffffff))
                                            .child("Lane matchup"),
                                    )
                                    .child(
                                        div()
                                            .id("bv-duel-close")
                                            .p(px(6.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.champ_duel_matchup = None;
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path("diff/icon-x.svg")
                                                    .size(px(16.0))
                                                    .text_color(c(TEXT_SECONDARY)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.0))
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(20.0))
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        icon_url.as_deref(),
                                        &name,
                                        44.0,
                                        8.0,
                                        white_a(0.15),
                                        true,
                                        true,
                                    ))
                                    .child(
                                        div()
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(format!("{name} vs {opp_name}")),
                                    )
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        opp_icon.as_deref(),
                                        &opp_name,
                                        44.0,
                                        8.0,
                                        white_a(0.15),
                                        true,
                                        true,
                                    )),
                            )
                            .child(
                                div()
                                    .my(px(16.0))
                                    .py(px(16.0))
                                    .border_t_1()
                                    .border_b_1()
                                    .border_color(white_a(0.085))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(stat(
                                        "Win rate",
                                        fmt_pct(duel.win_rate),
                                        c(TEXT_PRIMARY),
                                    ))
                                    .child(stat("vs average", format!("{:+.1} pp", d), d_col))
                                    .child(stat("Matches", fmt_int(duel.matches), c(TEXT_PRIMARY))),
                            )
                            .child(
                                div()
                                    .id("bv-duel-open")
                                    .h(px(36.0))
                                    .w_full()
                                    .rounded(px(8.0))
                                    .bg(c(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(7.0))
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(12.0))
                                    .text_color(c(SURFACE_0))
                                    .hover(|s| s.bg(c(0xffffff)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.champ_duel_matchup = None;
                                        this.open_champion(opp_id, role_for_open, None, cx);
                                    }))
                                    .child(format!("Open {opp_name} build"))
                                    .child(
                                        svg()
                                            .path("diff/icon-arrow-right.svg")
                                            .size(px(14.0))
                                            .text_color(c(SURFACE_0)),
                                    ),
                            ),
                    ),
            );
        }

        root.into_any_element()
    }
}

const SELF_ACCENT: u32 = 0x60a5fa;

fn vp_w_gap(gap: f32) -> bool {
    gap > 16.0
}

fn icon_url_is_missing(_catalog: &crate::data::CatalogIndex, _id: RuneId) -> bool {
    false
}

fn make_rune_listener(
    rune_id: RuneId,
    slot_idx: usize,
    is_secondary: bool,
    cx: &mut Context<DiffDesktopShell>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        let Some(b) = this.champ_build.as_ref() else {
            return;
        };
        let base = b.runes.selected_perk_ids.clone();
        let sub_id = b.runes.sub_style_id;
        let mut next = this.champ_custom_perks.clone().unwrap_or(base);
        while next.len() < 9 {
            next.push(RuneId(0));
        }
        if !is_secondary {
            if slot_idx < next.len() {
                next[slot_idx] = rune_id;
            }
        } else {
            let second = [next[4], next[5]];
            if second.contains(&rune_id) {
                return;
            }
            let tier_ids: Vec<RuneId> = this
                .catalog
                .runes_by_style
                .get(&sub_id)
                .map(|list| {
                    let mut list = list.clone();
                    list.sort_by_key(|r| r.id.0);
                    split_rune_style_rows(&list)
                        .1
                        .get(slot_idx)
                        .map(|tier| tier.iter().map(|r| r.id).collect())
                        .unwrap_or_default()
                })
                .unwrap_or_default();
            let same_row = second.iter().position(|id| tier_ids.contains(id));
            let mut second = second;
            if let Some(pos) = same_row {
                second[pos] = rune_id;
            } else {
                second[0] = second[1];
                second[1] = rune_id;
            }
            next[4] = second[0];
            next[5] = second[1];
        }
        this.champ_custom_perks = Some(next);
        this.champ_synced_runes = false;
        cx.notify();
    })
}
