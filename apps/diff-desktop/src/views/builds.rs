//! Champion "Builds" view — 1:1 port of `ChampionView.tsx` + `champion.css`
//! (`.bv-stage` / `.bv-app` / `.bv-center`: dithered hero header, 3-tab build deck,
//! interactive rune trees + shards, item path, 18-level skill order, items / matchups /
//! augments tabs, mode & lane-duel dialogs and 13-region widescreen scenery).

use std::collections::HashSet;

use diff_graphics::{ImageLookup, accent_dither_overlay_image, masthead_dither_grain_image};
use diff_types::{
    ChampionBuild, ChampionId, GameMode, ItemId, ItemStack, MatchupEntry, Role, RuneId, RuneInfo,
    SkillKey,
};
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

use crate::data::{
    fmt_int, fmt_pct, mode_icon_path, mode_label, role_icon_path, role_label, tier_label,
};
use crate::models::{
    ChampionTab, MatchupSort, SHARD_ROWS, build_item_sets_for_size, compute_skill_priority,
    filter_and_sort_matchups, split_rune_style_rows,
};
use crate::shell::DiffDesktopShell;

const CDRAGON_STYLES: &str = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles";

fn style_meta(style_id: u32) -> (&'static str, u32, &'static str) {
    match style_id {
        8000 => ("Precision", 0xe6b968, "7201_precision.png"),
        8100 => ("Domination", 0xfa727a, "7200_domination.png"),
        8200 => ("Sorcery", 0x9c9bff, "7202_sorcery.png"),
        8300 => ("Inspiration", 0x67c6ed, "7203_whimsy.png"),
        8400 => ("Resolve", 0x72d999, "7204_resolve.png"),
        _ => ("Runes", 0xa1a1aa, "7201_precision.png"),
    }
}

fn style_icon_url(style_id: u32) -> String {
    format!("{CDRAGON_STYLES}/{}", style_meta(style_id).2)
}

fn fmt_compact_games_count(games: u32) -> String {
    if games == 0 {
        "—".into()
    } else if games >= 100_000 {
        format!("{:.0}k", games as f32 / 1000.0)
    } else if games >= 1_000 {
        format!("{:.1}k", games as f32 / 1000.0)
    } else {
        games.to_string()
    }
}

#[derive(Clone)]
struct BuildChoice {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    win_rate: f32,
    games: u32,
    items: Vec<ItemId>,
}

fn build_choices(build: &ChampionBuild) -> Vec<BuildChoice> {
    let sets = &build.analytics.core_sets;
    let fallback_items: Vec<ItemId> = build.items.core.iter().take(3).copied().collect();
    let base_wr = build.win_rate;
    let base_games = build.analytics.total_games;
    if sets.is_empty() {
        return vec![BuildChoice {
            id: "rec",
            label: "Recommended",
            icon: "diff/icon-sparkles.svg",
            win_rate: base_wr,
            games: base_games,
            items: fallback_items,
        }];
    }

    let mut best_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    best_sorted.sort_by(|a, b| {
        let sa = a.win_rate + (a.games.max(10) as f32).log10() * 1.4;
        let sb = b.win_rate + (b.games.max(10) as f32).log10() * 1.4;
        sb.total_cmp(&sa)
    });
    let min_games = (15.0f32).max(sets[0].games as f32 * 0.05);
    let mut wr_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    wr_sorted.sort_by(|a, b| {
        let qa = a.games as f32 >= min_games;
        let qb = b.games as f32 >= min_games;
        qb.cmp(&qa).then_with(|| b.win_rate.total_cmp(&a.win_rate))
    });
    let mut common_sorted: Vec<&diff_types::ItemSetStat> = sets.iter().collect();
    common_sorted.sort_by(|a, b| b.games.cmp(&a.games));

    fn pick_unique<'a>(
        candidates: &[&'a diff_types::ItemSetStat],
        used: &mut HashSet<String>,
    ) -> Option<&'a diff_types::ItemSetStat> {
        for s in candidates {
            let sig: String = s
                .items
                .iter()
                .take(3)
                .map(|x| x.item_id.0.to_string())
                .collect::<Vec<_>>()
                .join("-");
            if !used.contains(&sig) && !s.items.is_empty() {
                used.insert(sig);
                return Some(*s);
            }
        }
        candidates.first().copied()
    }

    let mut used = HashSet::new();
    let rec = pick_unique(&best_sorted, &mut used);
    let high_wr = pick_unique(&wr_sorted, &mut used);
    let common = pick_unique(&common_sorted, &mut used);

    let mut out = Vec::new();
    if let Some(rec) = rec {
        out.push(BuildChoice {
            id: "rec",
            label: "Recommended",
            icon: "diff/icon-sparkles.svg",
            win_rate: rec.win_rate,
            games: rec.games,
            items: rec.items.iter().map(|x| x.item_id).take(5).collect(),
        });
    }
    if let Some(hw) = high_wr {
        if !rec.is_some_and(|r| std::ptr::eq(r, hw)) {
            out.push(BuildChoice {
                id: "wr",
                label: "Highest WR",
                icon: "diff/icon-trending-up.svg",
                win_rate: hw.win_rate,
                games: hw.games,
                items: hw.items.iter().map(|x| x.item_id).take(5).collect(),
            });
        }
    }
    if let Some(cm) = common {
        if !rec.is_some_and(|r| std::ptr::eq(r, cm))
            && !high_wr.is_some_and(|h| std::ptr::eq(h, cm))
        {
            out.push(BuildChoice {
                id: "common",
                label: "Most played",
                icon: "diff/icon-flame.svg",
                win_rate: cm.win_rate,
                games: cm.games,
                items: cm.items.iter().map(|x| x.item_id).take(5).collect(),
            });
        }
    }
    out
}

fn is_boot_id(id: ItemId, extra: &HashSet<ItemId>) -> bool {
    matches!(
        id.0,
        1001 | 2422 | 3006 | 3009 | 3010 | 3013 | 3020 | 3047 | 3111 | 3117 | 3158 | 3170 | 3171
            | 3172 | 3173 | 3174 | 3175 | 3176
    ) || extra.contains(&id)
}

struct ItemRoute {
    starter: Vec<ItemId>,
    stops: Vec<(ItemId, &'static str)>,
    situational: Vec<ItemId>,
}

fn item_route(build: &ChampionBuild, active_choice: Option<&BuildChoice>) -> ItemRoute {
    let mut boot_ids: HashSet<ItemId> = HashSet::new();
    for id in build
        .items
        .boots
        .iter()
        .copied()
        .chain(build.analytics.boots.iter().filter_map(|b| b.item_id))
    {
        boot_ids.insert(id);
    }

    let starter: Vec<ItemId> = build
        .analytics
        .starting_sets
        .first()
        .map(|s| s.items.iter().map(|x| x.item_id).collect())
        .unwrap_or_else(|| build.items.starter.clone());

    let raw_core: Vec<ItemId> = match active_choice {
        Some(ch) if !ch.items.is_empty() => ch.items.clone(),
        _ => build.items.core.clone(),
    };

    let boot_in_core = raw_core.iter().copied().find(|&id| is_boot_id(id, &boot_ids));
    let boot_id = boot_in_core
        .or_else(|| build.analytics.boots.iter().find_map(|b| b.item_id))
        .or_else(|| build.items.boots.first().copied());

    let non_boot_core: Vec<ItemId> = raw_core
        .iter()
        .copied()
        .filter(|&id| !is_boot_id(id, &boot_ids))
        .collect();

    let mut used: HashSet<ItemId> = HashSet::new();
    if let Some(b) = boot_id {
        used.insert(b);
    }
    let mut legendaries: Vec<ItemId> = Vec::new();
    let mut push_unique = |id: ItemId, used: &mut HashSet<ItemId>, legendaries: &mut Vec<ItemId>| {
        if used.contains(&id) || is_boot_id(id, &boot_ids) {
            return;
        }
        used.insert(id);
        legendaries.push(id);
    };
    for id in non_boot_core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for &id in &build.items.core {
        push_unique(id, &mut used, &mut legendaries);
    }
    for slot in [
        &build.analytics.item_1,
        &build.analytics.item_2,
        &build.analytics.item_3,
        &build.analytics.item_4,
        &build.analytics.item_5,
    ] {
        for s in slot {
            if legendaries.len() >= 5 {
                break;
            }
            if let Some(id) = s.item_id {
                push_unique(id, &mut used, &mut legendaries);
            }
        }
    }
    for &id in &build.items.situational {
        if legendaries.len() >= 5 {
            break;
        }
        push_unique(id, &mut used, &mut legendaries);
    }

    let mut stops: Vec<(ItemId, &'static str)> = Vec::new();
    if let Some(&id) = legendaries.first() {
        stops.push((id, "1st"));
    }
    if let Some(b) = boot_id {
        stops.push((b, "Boots"));
    }
    let labels = ["2nd", "3rd", "4th", "5th"];
    for (i, label) in labels.iter().enumerate() {
        if let Some(&id) = legendaries.get(i + 1) {
            stops.push((id, label));
        }
    }

    let situational: Vec<ItemId> = build
        .items
        .situational
        .iter()
        .copied()
        .filter(|id| !used.contains(id) && !is_boot_id(*id, &boot_ids))
        .take(4)
        .collect();

    ItemRoute {
        starter,
        stops,
        situational,
    }
}

fn wr_color(win_rate: f32) -> gpui::Hsla {
    if win_rate >= 51.5 {
        c(0x60a5fa)
    } else if win_rate < 49.5 {
        c(0xf87171)
    } else {
        c(0xe4e4e7)
    }
}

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
            &info.map(|i| i.name.clone()).unwrap_or_else(|| format!("#{}", id.0)),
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
            if selected {
                c(ring_hex)
            } else {
                white_a(0.05)
            },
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

    fn bv_small_link(&self, id: &'static str, label: &str, icon: Option<&'static str>, accent: bool) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(5.0))
            .cursor_pointer()
            .font_family(FONT_SANS)
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_size(px(11.5))
            .when(accent, |el| el.text_color(c(SURFACE_0)))
            .when(!accent, |el| {
                el.text_color(c(TEXT_SECONDARY))
                    .hover(|s| s.text_color(c(ACCENT_GOLD)))
            })
            .child(label.to_string())
            .when_some(icon, |el, p| {
                el.child(svg().path(p).size(px(14.0)).text_color(c(TEXT_SECONDARY)))
            })
            .when(accent, |el| {
                el.bg(c(TEXT_PRIMARY)).px(px(14.0)).h(px(36.0)).rounded(px(8.0))
            })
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
        let gap = if vp_w <= 876.0 {
            16.0
        } else {
            26.0
        };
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

        // ── Hero header ──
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
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(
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
            let mut identity_row = div()
                .relative()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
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
                                            el.child(div().w(px(3.0)).h(px(3.0)).rounded_full().bg(c(TEXT_LOW)))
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
                            .text_color(if is_pinned { c(accent) } else { c(TEXT_SECONDARY) }),
                    ),
            );

            let display_wr = active_choice
                .map(|c| c.win_rate)
                .or_else(|| build.as_ref().map(|b| b.win_rate))
                .unwrap_or(50.0);
            let total_games = build.as_ref().map(|b| b.analytics.total_games).unwrap_or(0);

            let stat_col = |value: String, label: &'static str, color: gpui::Hsla, first: bool| {
                div()
                    .when(!first, |el| el.border_l_1().border_color(white_a(0.15)).pl(px(21.0)))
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
                        "—".into()
                    },
                    "Matches",
                    c(TEXT_PRIMARY),
                    false,
                ));

            hero.child(topbar).child(identity_row).child(stats)
        };

        // ── Nav bar ──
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
        let cur_tab = if !is_ranked && self.champ_tab == ChampionTab::Matchups {
            ChampionTab::Overview
        } else if !has_augments && self.champ_tab == ChampionTab::Augments {
            ChampionTab::Overview
        } else {
            self.champ_tab
        };

        let tabs_el = div()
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
                    .child(
                        svg()
                            .path(icon)
                            .size(px(16.0))
                            .text_color(if active { c(accent) } else { c(TEXT_SECONDARY) }),
                    )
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
                let label = sp.map(|s| s.name.clone()).unwrap_or_else(|| format!("Spell {}", sid.0));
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
                    "Syncing…"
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

        // ── Content area ──
        let content: AnyElement = if is_loading {
            div()
                .py(px(80.0))
                .flex()
                .justify_center()
                .text_size(px(12.0))
                .text_color(c(TEXT_MUTED))
                .child("Loading build…")
                .into_any_element()
        } else {
            let build_ref = build.as_ref().unwrap();
            match cur_tab {
                ChampionTab::Overview => self.bv_render_overview(
                    build_ref,
                    &choice_list,
                    selected_choice_idx,
                    &profile,
                    accent,
                    is_ranked,
                    key.as_deref(),
                    gap,
                    right_col_w,
                    cx,
                ),
                ChampionTab::Items => self.bv_render_items_tab(
                    build_ref,
                    &choice_list,
                    selected_choice_idx,
                    &self.rt.clone(),
                    cx,
                ),
                ChampionTab::Matchups => self.bv_render_matchups_tab(
                    build_ref,
                    &self.rt.clone(),
                    cx,
                ),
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
                "{name} · {}{} · Patch {build_patch_footer}",
                mode_label(mode),
                if is_ranked { " · Emerald+" } else { "" }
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

        // ── Mode selector dialog ──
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

        // ── Lane matchup duel dialog ──
        if let Some(duel) = self.champ_duel_matchup.clone() {
            if let Some(b) = build.as_ref() {
                let opp = self.catalog.champions.get(&duel.opponent_id).cloned();
                let opp_name = opp
                    .as_ref()
                    .map(|o| o.name.clone())
                    .unwrap_or_else(|| format!("#{}", duel.opponent_id.0));
                let d = duel.delta;
                let d_col = if d >= 0.0 { c(ACCENT_EMERALD) } else { c(ACCENT_RED) };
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
                                        .child(stat("Win rate", fmt_pct(duel.win_rate), c(TEXT_PRIMARY)))
                                        .child(stat(
                                            "vs average",
                                            format!("{:+.1} pp", d),
                                            d_col,
                                        ))
                                        .child(stat(
                                            "Matches",
                                            fmt_int(duel.matches),
                                            c(TEXT_PRIMARY),
                                        )),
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
        }

        root.into_any_element()
    }

    fn bv_render_overview(
        &self,
        build: &ChampionBuild,
        choices: &[BuildChoice],
        selected_idx: usize,
        profile: &diff_graphics::RegionProfile,
        accent: u32,
        is_ranked: bool,
        champ_key: Option<&str>,
        gap: f32,
        right_col_w: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active_choice = choices.get(selected_idx);
        let route = item_route(build, active_choice);

        // ── Build choice cards ──
        let choices_el = if choices.is_empty() {
            None
        } else {
            Some(
                div()
                    .grid()
                    .grid_cols(3)
                    .gap(px(12.0))
                    .children(choices.iter().enumerate().map(|(idx, choice)| {
                        let active = idx == selected_idx;
                        div()
                            .id(("bv-choice", idx))
                            .relative()
                            .p(px(15.0))
                            .pb(px(15.0))
                            .rounded(px(12.0))
                            .border_1()
                            .when(active, |el| {
                                el.overflow_hidden()
                                    .border_color(c_alpha(accent, 0.46))
                                    .bg(c_alpha(accent, 0.06))
                                    .child(
                                        img(accent_dither_overlay_image(accent, true))
                                            .absolute()
                                            .inset_0()
                                            .size_full()
                                            .object_fit(gpui::ObjectFit::Cover),
                                    )
                            })
                            .when(!active, |el| {
                                el.bg(c(SURFACE_1)).border_color(white_a(0.085))
                            })
                            .hover(|s| {
                                s.border_color(white_a(0.15)).bg(c(SURFACE_2))
                            })
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.champ_selected_core_idx = idx;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(13.0))
                                    .text_color(if active {
                                        c(TEXT_PRIMARY)
                                    } else {
                                        c(0xd4d4d8)
                                    })
                                    .child(
                                        svg()
                                            .path(choice.icon)
                                            .size(px(14.0))
                                            .text_color(if active {
                                                c(accent)
                                            } else {
                                                c(TEXT_SECONDARY)
                                            }),
                                    )
                                    .child(choice.label)
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .w(px(14.0))
                                            .h(px(14.0))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(if active {
                                                c(accent)
                                            } else {
                                                white_a(0.15)
                                            })
                                            .when(active, |el| el.bg(c(accent)).p(px(3.0)))
                                            .when(active, |el| {
                                                el.child(
                                                    div()
                                                        .size_full()
                                                        .rounded_full()
                                                        .bg(c(SURFACE_2)),
                                                )
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .children(choice.items.iter().take(3).map(|&id| {
                                                self.bv_item_icon(
                                                    id,
                                                    34.0,
                                                    6.0,
                                                    self.champ_hovered_item == Some(id),
                                                )
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .items_end()
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_size(px(17.0))
                                                    .line_height(px(19.0))
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child(fmt_pct(choice.win_rate)),
                                            )
                                            .child(
                                                div()
                                                    .mt(px(3.0))
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(11.0))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .child(format!(
                                                        "{} games",
                                                        fmt_compact_games_count(choice.games)
                                                    )),
                                            ),
                                    ),
                            )
                    })),
            )
        };

        // ── Runes column ──
        let primary_style = build.runes.primary_style_id;
        let sub_style = build.runes.sub_style_id;
        let (primary_name, primary_hex, _) = style_meta(primary_style);
        let (sub_name, sub_hex, _) = style_meta(sub_style);
        let base_perks = build.runes.selected_perk_ids.clone();
        let active_perks: Vec<RuneId> = self
            .champ_custom_perks
            .clone()
            .unwrap_or_else(|| base_perks.clone());
        let runes_dirty = self
            .champ_custom_perks
            .as_ref()
            .is_some_and(|custom| custom.iter().zip(base_perks.iter()).any(|(a, b)| a != b));
        let keystone_info = active_perks.first().and_then(|rid| self.catalog.runes.get(rid));

        let primary_rows = self
            .catalog
            .runes_by_style
            .get(&primary_style)
            .map(|list| {
                let mut list = list.clone();
                list.sort_by_key(|r| r.id.0);
                split_rune_style_rows(&list)
            })
            .unwrap_or_else(|| (Vec::new(), Vec::new()));
        let sub_rows = self
            .catalog
            .runes_by_style
            .get(&sub_style)
            .map(|list| {
                let mut list = list.clone();
                list.sort_by_key(|r| r.id.0);
                split_rune_style_rows(&list)
            })
            .unwrap_or_else(|| (Vec::new(), Vec::new()));

        let mut primary_tree = div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .max_w(px(167.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .text_color(c(0xd4d4d8))
                    .child(self.bv_style_icon(primary_style, 19.0))
                    .child(div().text_color(c(primary_hex)).child(primary_name)),
            );

        // Keystones
        let keystone_size = if primary_rows.0.len() >= 4 {
            if gap > 20.0 { 33.0 } else { 30.0 }
        } else if gap > 20.0 {
            42.0
        } else if gap > 16.0 {
            38.0
        } else {
            35.0
        };
        primary_tree = primary_tree.child(
            div()
                .flex()
                .items_center()
                .justify_around()
                .gap(px(if primary_rows.0.len() >= 4 { 3.0 } else { 5.0 }))
                .w_full()
                .max_w(px(155.0))
                .min_h(px(33.0))
                .children(primary_rows.0.iter().map(|r| {
                    let selected = active_perks.first() == Some(&r.id);
                    div()
                        .id(SharedString::from(format!("bv-rune-{}", r.id.0)))
                        .cursor_pointer()
                        .on_click(make_rune_listener(r.id, 0, false, cx))
                        .child(self.bv_rune_button(r, keystone_size, selected, primary_hex))
                })),
        );
        let normal_rune = if gap > 20.0 { 33.0 } else if gap > 16.0 { 30.0 } else { 28.0 };
        for (t_idx, tier) in primary_rows.1.iter().take(3).enumerate() {
            primary_tree = primary_tree.child(
                div()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap(px(10.0))
                    .w_full()
                    .max_w(px(155.0))
                    .min_h(px(33.0))
                    .children(tier.iter().map(|r| {
                        let selected = active_perks.get(t_idx + 1) == Some(&r.id);
                        div()
                            .id(SharedString::from(format!("bv-rune-{}-{}", t_idx, r.id.0)))
                            .cursor_pointer()
                            .on_click(make_rune_listener(r.id, t_idx + 1, false, cx))
                            .child(self.bv_rune_button(r, normal_rune, selected, primary_hex))
                    })),
            );
        }

        // Secondary tree
        let mut sub_tree = div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .max_w(px(167.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .text_color(c(0xd4d4d8))
                    .child(self.bv_style_icon(sub_style, 19.0))
                    .child(div().text_color(c(sub_hex)).child(sub_name)),
            );
        for (t_idx, tier) in sub_rows.1.iter().take(3).enumerate() {
            sub_tree = sub_tree.child(
                div()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap(px(10.0))
                    .w_full()
                    .max_w(px(155.0))
                    .min_h(px(33.0))
                    .children(tier.iter().map(|r| {
                        let selected =
                            active_perks.get(4) == Some(&r.id) || active_perks.get(5) == Some(&r.id);
                        div()
                            .id(SharedString::from(format!("bv-subrune-{}-{}", t_idx, r.id.0)))
                            .cursor_pointer()
                            .on_click(make_rune_listener(r.id, t_idx, true, cx))
                            .child(self.bv_rune_button(r, normal_rune, selected, sub_hex))
                    })),
            );
        }
        // Stat shards
        sub_tree = sub_tree.child(
            div()
                .flex()
                .items_center()
                .justify_around()
                .gap(px(6.0))
                .w_full()
                .max_w(px(155.0))
                .pt(px(11.0))
                .border_t_1()
                .border_color(white_a(0.085))
                .children(SHARD_ROWS.iter().enumerate().map(|(row_idx, row)| {
                    let shard_id = active_perks.get(6 + row_idx).copied().unwrap_or(row[0].0);
                    let meta = row.iter().find(|(id, _, _)| *id == shard_id).unwrap_or(&row[0]);
                    let icon_url = self.catalog.runes.get(&shard_id).map(|r| r.icon_url.clone());
                    let short = meta.2;
                    div()
                        .id(SharedString::from(format!("bv-shard-{row_idx}")))
                        .w(px(26.0))
                        .h(px(26.0))
                        .rounded_full()
                        .border_1()
                        .border_color(white_a(0.15))
                        .bg(c(SURFACE_2))
                        .cursor_pointer()
                        .hover(|s| s.border_color(c(accent)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(9.0))
                        .text_color(c(TEXT_PRIMARY))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(b) = this.champ_build.as_ref() else {
                                return;
                            };
                            let mut next = this
                                .champ_custom_perks
                                .clone()
                                .unwrap_or_else(|| b.runes.selected_perk_ids.clone());
                            while next.len() < 9 {
                                next.push(RuneId(0));
                            }
                            let row = SHARD_ROWS[row_idx];
                            let cur_id = next[6 + row_idx];
                            let cur_idx = row.iter().position(|(id, _, _)| *id == cur_id);
                            let next_idx = match cur_idx {
                                Some(i) => (i + 1) % row.len(),
                                None => 0,
                            };
                            next[6 + row_idx] = row[next_idx].0;
                            this.champ_custom_perks = Some(next);
                            this.champ_synced_runes = false;
                            cx.notify();
                        }))
                        .when_some(icon_url, |el, url| {
                            el.child(
                                div().w(px(20.0)).h(px(20.0)).child(
                                    match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
                                        ImageLookup::Ready(render_img) => {
                                            img(render_img).size_full().object_fit(gpui::ObjectFit::Contain).into_any_element()
                                        }
                                        _ => div().into_any_element(),
                                    },
                                ),
                            )
                            .when(icon_url_is_missing(&self.catalog, shard_id), |el| {
                                el.child(short)
                            })
                        })
                        .when(self.catalog.runes.get(&shard_id).and_then(|r| {
                            if r.icon_url.is_empty() { None } else { Some(()) }
                        }).is_none(), |el| el.child(short))
                })),
        );

        let rune_head_right: AnyElement = if runes_dirty {
            div()
                .id("bv-runes-reset")
                .flex()
                .items_center()
                .gap(px(5.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(11.5))
                .text_color(c(TEXT_SECONDARY))
                .hover(|s| s.text_color(c(accent)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.champ_custom_perks = None;
                    this.champ_synced_runes = false;
                    cx.notify();
                }))
                .child(
                    svg()
                        .path("diff/icon-rotate.svg")
                        .size(px(14.0))
                        .text_color(c(TEXT_SECONDARY)),
                )
                .child("Reset")
                .into_any_element()
        } else {
            div()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(11.5))
                .text_color(c(TEXT_SECONDARY))
                .child(
                    keystone_info
                        .map(|k| k.name.clone())
                        .unwrap_or_else(|| build.runes.name.clone()),
                )
                .into_any_element()
        };

        let runes_col = div()
            .flex()
            .flex_col()
            .flex_grow(0.86)
            .flex_basis(px(0.0))
            .min_w(px(if gap > 20.0 { 325.0 } else { 0.0 }))
            .pr(px(gap))
            .border_r_1()
            .border_color(white_a(0.085))
            .child(self.bv_section_head("Runes", Some(rune_head_right)))
            .child(
                div()
                    .mt(px(18.0))
                    .flex()
                    .flex_1()
                    .items_stretch()
                    .justify_around()
                    .gap(px(16.0))
                    .child(primary_tree)
                    .child(sub_tree),
            );

        // ── Item path ──
        let mut route_el = div()
            .mt(px(16.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(2.0));
        let item_size = if gap > 20.0 { 46.0 } else if vp_w_gap(gap) { 41.0 } else { 36.0 };
        if !route.starter.is_empty() {
            let starter_size = item_size * 0.8;
            route_el = route_el
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .h(px(item_size))
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .children(route.starter.iter().take(2).map(|&id| {
                                    self.bv_item_icon(id, starter_size, 6.0, self.champ_hovered_item == Some(id))
                                })),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_size(px(10.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child("Start"),
                        ),
                )
                .child(
                    div().mt(px(-17.0)).child(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(14.0))
                            .text_color(c(0x646471)),
                    ),
                );
        }
        let stops_len = route.stops.len();
        for (idx, (id, label)) in route.stops.iter().enumerate() {
            route_el = route_el.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .child(self.bv_item_icon(*id, item_size, 8.0, self.champ_hovered_item == Some(*id)))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(10.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(*label),
                    ),
            );
            if idx + 1 < stops_len {
                route_el = route_el.child(
                    div().mt(px(-17.0)).child(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(14.0))
                            .text_color(c(0x646471)),
                    ),
                );
            }
        }

        let mut right_col = div()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(18.0))
            .flex_grow(1.65)
            .flex_basis(px(0.0))
            .min_w(px(0.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(self.bv_section_head(
                        "Item path",
                        Some(
                            div()
                                .id("bv-goto-items")
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(11.5))
                                .text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(accent)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.champ_tab = ChampionTab::Items;
                                    cx.notify();
                                }))
                                .child("Compare")
                                .child(
                                    svg()
                                        .path("diff/icon-arrow-right.svg")
                                        .size(px(14.0))
                                        .text_color(c(TEXT_SECONDARY)),
                                )
                                .into_any_element(),
                        ),
                    ))
                    .child(route_el)
                    .when(!route.situational.is_empty(), |el| {
                        el.child(
                            div()
                                .mt(px(16.0))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(14.0))
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(11.5))
                                .text_color(c(TEXT_SECONDARY))
                                .child("Situational")
                                .children(route.situational.iter().map(|&id| {
                                    let info = self.catalog.items.get(&id);
                                    let short_name = info
                                        .map(|i| {
                                            i.name
                                                .split(' ')
                                                .take(2)
                                                .collect::<Vec<_>>()
                                                .join(" ")
                                        })
                                        .unwrap_or_else(|| id.0.to_string());
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(11.0))
                                        .text_color(c(0xd4d4d8))
                                        .child(self.bv_item_icon(
                                            id,
                                            26.0,
                                            6.0,
                                            self.champ_hovered_item == Some(id),
                                        ))
                                        .child(short_name)
                                })),
                        )
                    }),
            );

        // ── Skill order matrix ──
        let max_order = compute_skill_priority(&build.skill_order);
        let mut skillmap_header = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(div().w(px(26.0)))
            .children((0..18).map(|i| {
                let is_ult = build
                    .skill_order
                    .get(i)
                    .is_some_and(|s| *s == SkillKey::R);
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_size(px(10.0))
                    .text_color(if is_ult { c(ACCENT_GOLD) } else { c(TEXT_LOW) })
                    .child((i + 1).to_string())
            }));
        let mut skill_rows = vec![skillmap_header.into_any_element()];
        for skill in [SkillKey::Q, SkillKey::W, SkillKey::E, SkillKey::R] {
            let letter = match skill {
                SkillKey::Q => "Q",
                SkillKey::W => "W",
                SkillKey::E => "E",
                SkillKey::R => "R",
            };
            let spell_url = champ_key.map(|k| {
                let file = if k == "Ryze" && skill == SkillKey::Q {
                    "RyzeQWrapper.png".to_string()
                } else {
                    format!("{k}{letter}.png")
                };
                format!(
                    "https://ddragon.leagueoflegends.com/cdn/{}/img/spell/{}",
                    normalize_ddragon_patch(&build.patch),
                    file
                )
            });
            let icon_el: AnyElement = match spell_url.as_deref().and_then(|u| {
                match self.image_cache.get_or_request_uncropped(u, &self.rt) {
                    ImageLookup::Ready(img) => Some(img),
                    _ => None,
                }
            }) {
                Some(render_img) => img(render_img)
                    .w(px(23.0))
                    .h(px(23.0))
                    .rounded(px(5.0))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element(),
                None => div()
                    .w(px(23.0))
                    .h(px(23.0))
                    .rounded(px(5.0))
                    .bg(c(SURFACE_2))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(10.0))
                    .text_color(c(0xe4e4e7))
                    .child(letter)
                    .into_any_element(),
            };
            let mut row = div().flex().items_center().gap(px(3.0)).child(icon_el);
            for lvl in 0..18 {
                let picked = build
                    .skill_order
                    .get(lvl)
                    .is_some_and(|s| *s == skill);
                row = row.child(
                    div()
                        .flex_1()
                        .h(px(23.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(11.0))
                        .when(picked, |el| {
                            el.when(skill == SkillKey::R, |r| {
                                r.bg(c_alpha(ACCENT_GOLD, 0.12))
                                    .border_1()
                                    .border_color(c_alpha(ACCENT_GOLD, 0.28))
                                    .text_color(c(ACCENT_GOLD))
                            })
                            .when(skill != SkillKey::R, |r| {
                                r.bg(c_alpha(accent, 0.09))
                                    .border_1()
                                    .border_color(c_alpha(accent, 0.18))
                                    .text_color(c(accent))
                            })
                            .child(letter)
                        })
                        .when(!picked, |el| {
                            el.child(
                                div()
                                    .w(px(2.0))
                                    .h(px(2.0))
                                    .rounded_full()
                                    .bg(white_a(0.16)),
                            )
                        }),
                );
            }
            skill_rows.push(row.into_any_element());
        }
        let _ = right_col_w;

        let max_el = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .font_family(FONT_MONO)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(13.0))
            .text_color(c(TEXT_PRIMARY))
            .children(max_order.iter().enumerate().flat_map(|(i, k)| {
                let letter = match k {
                    SkillKey::Q => "Q",
                    SkillKey::W => "W",
                    SkillKey::E => "E",
                    SkillKey::R => "R",
                };
                let mut items: Vec<AnyElement> = vec![div()
                    .text_color(if i == 0 { c(accent) } else { c(TEXT_PRIMARY) })
                    .child(letter)
                    .into_any_element()];
                if i + 1 < max_order.len() {
                    items.push(
                        svg()
                            .path("diff/icon-chevron-right.svg")
                            .size(px(14.0))
                            .text_color(c(0x646471))
                            .into_any_element(),
                    );
                }
                items
            }));

        right_col = right_col.child(
            div()
                .flex()
                .flex_col()
                .pt(px(17.0))
                .border_t_1()
                .border_color(white_a(0.085))
                .child(self.bv_section_head("Skill order", Some(max_el.into_any_element())))
                .child(
                    div()
                        .mt(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .children(skill_rows),
                ),
        );

        let mainbuild = div()
            .mt(px(22.0))
            .mb(px(22.0))
            .flex()
            .items_stretch()
            .gap(px(gap))
            .child(runes_col)
            .child(right_col);

        // ── Lane matchups summary ──
        let matchups_el: Option<AnyElement> = if is_ranked && !build.matchups.is_empty() {
            let mut by_delta: Vec<&MatchupEntry> = build.matchups.iter().collect();
            by_delta.sort_by(|a, b| b.delta.total_cmp(&a.delta));
            let strong: Vec<MatchupEntry> = by_delta.iter().take(3).map(|m| (*m).clone()).collect();
            let mut rev = by_delta.clone();
            rev.reverse();
            let weak: Vec<MatchupEntry> = rev.iter().take(3).map(|m| (*m).clone()).collect();
            let mut cols = div().mt(px(14.0)).grid().grid_cols(2).gap(px(gap * 2.0));
            for (title, list, bad) in [
                ("Strong against", strong, false),
                ("Weak against", weak, true),
            ] {
                let col_color = if bad { c(ACCENT_RED) } else { c(ACCENT_EMERALD) };
                let mut col = div().flex().flex_col().child(
                    div()
                        .mb(px(5.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(10.5))
                        .text_color(c(TEXT_SECONDARY))
                        .child(title.to_uppercase()),
                );
                for (i, m_ref) in list.iter().enumerate() {
                    let m = m_ref.clone();
                    let m_for_click = m.clone();
                    let opp = self.catalog.champions.get(&m.opponent_id).cloned();
                    let opp_name = opp
                        .as_ref()
                        .map(|o| o.name.clone())
                        .unwrap_or_else(|| format!("#{}", m.opponent_id.0));
                    let opp_icon = opp.as_ref().map(|o| o.icon_url.clone());
                    let delta = m.delta;
                    let row = div()
                        .id(SharedString::from(format!("bv-opp-{title}-{}", m.opponent_id.0)))
                        .min_h(px(49.0))
                        .px(px(4.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .text_size(px(13.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(white_a(0.03)))
                        .when(i > 0, |el| el.border_t_1().border_color(white_a(0.06)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.champ_duel_matchup = Some(m_for_click.clone());
                            cx.notify();
                        }))
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            opp_icon.as_deref(),
                            &opp_name,
                            30.0,
                            6.0,
                            white_a(0.15),
                            true,
                            true,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(TEXT_PRIMARY))
                                .child(opp_name),
                        )
                        .child(
                            div()
                                .w(px(64.0))
                                .h(px(6.0))
                                .bg(white_a(0.10))
                                .child(
                                    div()
                                        .h_full()
                                        .w(px((64.0 * (delta.abs() * 20.0).min(100.0) / 100.0).max(2.0)))
                                        .when(delta >= 0.0, |el| el.bg(c(ACCENT_EMERALD)))
                                        .when(delta < 0.0, |el| el.bg(c(ACCENT_RED))),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(11.0))
                                .text_color(col_color)
                                .child(format!("{delta:+.1}")),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(12.0))
                                .text_color(c(TEXT_PRIMARY))
                                .child(fmt_pct(m.win_rate)),
                        )
                        .child(
                            svg()
                                .path("diff/icon-chevron-right.svg")
                                .size(px(14.0))
                                .text_color(c(0x71717a)),
                        );
                    col = col.child(row);
                }
                cols = cols.child(col);
            }
            Some(
                div()
                    .pt(px(18.0))
                    .border_t_1()
                    .border_color(white_a(0.085))
                    .child(self.bv_section_head(
                        "Lane matchups",
                        Some(
                            div()
                                .id("bv-view-all-matchups")
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(11.5))
                                .text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(accent)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.champ_tab = ChampionTab::Matchups;
                                    cx.notify();
                                }))
                                .child("View all")
                                .child(
                                    svg()
                                        .path("diff/icon-arrow-right.svg")
                                        .size(px(14.0))
                                        .text_color(c(TEXT_SECONDARY)),
                                )
                                .into_any_element(),
                        ),
                    ))
                    .child(cols)
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .flex()
            .flex_col()
            .when_some(choices_el, |el, ch| el.child(ch))
            .child(mainbuild)
            .when_some(matchups_el, |el, m| el.child(m))
            .into_any_element()
    }

    fn bv_render_items_tab(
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
                        el.text_color(c(SELF_ACCENT))
                            .bg(c_alpha(SELF_ACCENT, 0.09))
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
                        .child(
                            svg()
                                .path(icon)
                                .size(px(14.0))
                                .text_color(if is_current {
                                    c(accent_hex)
                                } else {
                                    c(TEXT_PRIMARY)
                                }),
                        )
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
                    .child(div().flex_grow(2.0).flex_basis(px(265.0)).min_w(px(200.0)).child(left))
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
                let name = info.map(|i| i.name.clone()).unwrap_or_else(|| format!("#{}", id.0));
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
                    .child(
                        div()
                            .grid()
                            .grid_cols(4)
                            .gap(px(12.0))
                            .children(build.items.situational.iter().map(|&id| {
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
                            })),
                    )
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
                    .child(div().flex_grow(2.0).flex_basis(px(265.0)).min_w(px(200.0)).child(cap("Item order", true)))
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

    fn bv_render_matchups_tab(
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
            .children([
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
                        el.text_color(c(TEXT_SECONDARY)).hover(|s| s.text_color(c(TEXT_PRIMARY)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.champ_matchup_sort = sort;
                        cx.notify();
                    }))
                    .child(label)
            }));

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
                    .id(SharedString::from(format!("bv-matchup-{}", m.opponent_id.0)))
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

    fn bv_render_augments_tab(&self, build: &ChampionBuild) -> AnyElement {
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

const SELF_ACCENT: u32 = 0x60a5fa;

fn vp_w_gap(gap: f32) -> bool {
    gap > 16.0
}

fn normalize_ddragon_patch(patch: &str) -> String {
    let parts: Vec<&str> = patch.split('.').collect();
    if parts.len() >= 3 {
        patch.to_string()
    } else if parts.len() == 2 {
        format!("{}.{}.1", parts[0], parts[1])
    } else {
        "15.1.1".into()
    }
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
