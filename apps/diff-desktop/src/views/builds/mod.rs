//! Champion "Builds" view — Patyna design system (V5 prototype implemented natively in GPUI).
//!
//! Layout structure:
//! - Unified animated Patyna landscape backdrop (shared with Tier List)
//! - Clean Patyna hero masthead over the landscape (portrait, metadata, name, tier, pin)
//! - Framed Patyna `.sheet` card:
//!   - `.tools` toolbar: Back | Overview | Items | Matchups | Augments + role + mode + Minimum Rank selector + searchable `vs` Opponent finder + subdued mint Import/Sync CTA
//!   - `.stats` champion-level summary strip with 13-bar Patyna win-rate meter
//!   - Optional `.lane4` Matchup Context Banner when an opponent is selected
//!   - Tab content (Overview 3-column Trio, 6-column interactive Items shop, Matchups, Augments)
//! - Compact Patyna action footer beneath the sheet: Default / N changes status, Undo/Redo, Compare Original (`Space`), Shortcuts (`?`).

mod augments;
mod items;
mod matchups;
pub mod model;
pub(crate) mod overview;

use std::sync::Arc;

use diff_graphics::ImageLookup;
use diff_types::{ChampionBuild, GameMode, ItemId, Role, RuneId, RuneInfo, SkillKey, Tier};
use diff_ui::{
    FONT_DISPLAY, FONT_MONO, FONT_SANS, PATYNA_ACCENT, PATYNA_BASE, PATYNA_COAL, PATYNA_GOLD_COIN,
    PATYNA_GOLD_TEXT, PATYNA_HOVER, PATYNA_IMPORT_BG, PATYNA_MID_BOT, PATYNA_MID_TOP,
    PATYNA_POPUP_BG, PATYNA_RAISED, PATYNA_SELECTED_CARD, PATYNA_SELECTED_ROW, PATYNA_SKILL_CELL,
    PATYNA_SKILL_TRACK_BG, PATYNA_SKILL_ULT_BG, PATYNA_SKILL_UP_BG, PATYNA_SKILL_UP_FG,
    PATYNA_SURFACE, PATYNA_TEXT_MUTED, PATYNA_TEXT_NUM, PATYNA_TEXT_PRIMARY, PATYNA_TEXT_SECONDARY,
    PATYNA_TIER_S_PLUS, PATYNA_WR_WEAK, black_a, c, c_alpha, game_icon, patyna_border,
    patyna_border_seam, patyna_frame, patyna_popup_border, patyna_selected, patyna_tier_hex,
    patyna_wr_tone,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, MouseButton, ObjectFit, RenderImage, SharedString, deferred,
    div, img, linear_color_stop, linear_gradient, point, px, relative, svg,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;

use crate::data::{
    MODES, ROLES_FIVE, fmt_int, fmt_pct, mode_icon_path, mode_label, normalize_query,
    role_icon_path, role_label, tier_label,
};
use crate::models::{
    ActiveDialog, ChampionTab, MatchupSort, SHARD_ROWS, compute_skill_priority,
    filter_and_sort_matchups, split_rune_style_rows,
};
use crate::shell::DiffDesktopShell;
use crate::views::shared::{
    cdragon_style_icon_url as style_icon_url, fmt_compact_games as fmt_compact_games_count,
    normalize_ddragon_patch, rune_style_meta as style_meta,
};
use crate::views::tierlist::landscape::patyna_backdrop_geometry;
use model::{
    BUILD_RANKS, BUILD_SLOT_BADGES, BUILD_SLOT_LABELS, BuildChoice, apply_rune_selection,
    build_choices, build_item_shop_view, count_rune_diffs, default_six_slots, effective_six_slots,
    is_rune_changed, item_route, matchup_tactical_note, ordered_spell_pair, rune_replaced_by,
    short_item_name, spell_pair_options, spell_tactical_note,
};

fn filter_hint(label: &'static str) -> impl IntoElement {
    div()
        .bg(c(PATYNA_POPUP_BG))
        .rounded(px(4.0))
        .px(px(9.0))
        .py(px(5.0))
        .text_color(c(PATYNA_TEXT_PRIMARY))
        .child(label)
}

impl DiffDesktopShell {
    pub(crate) fn selected_core_items(
        build: &ChampionBuild,
        choice_idx: usize,
    ) -> Option<Vec<ItemId>> {
        build_choices(build)
            .get(choice_idx)
            .map(|choice| choice.items.clone())
            .filter(|items| !items.is_empty())
    }

    pub(super) fn bv_lookup_icon(&self, url: Option<&str>, crop: bool) -> Option<Arc<RenderImage>> {
        let u = url.filter(|s| !s.is_empty())?;
        let res = if crop {
            self.image_cache.get_or_request(u, &self.rt)
        } else {
            self.image_cache.get_or_request_uncropped(u, &self.rt)
        };
        match res {
            ImageLookup::Ready(im) => Some(im),
            _ => None,
        }
    }

    pub(super) fn bv_item_icon(
        &self,
        id: ItemId,
        size: f32,
        radius: f32,
        highlighted: bool,
    ) -> AnyElement {
        let info = self.catalog.items.get(&id);
        let border = if highlighted {
            c(PATYNA_ACCENT)
        } else {
            c_alpha(PATYNA_BASE, 0.0)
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

    /// Rich Patyna tooltip for an item: icon, name, total gold, plaintext,
    /// plus component recipe breakdown & combine cost when available.
    pub(super) fn bv_item_tooltip(&self, id: ItemId) -> AnyElement {
        let info = self.catalog.items.get(&id);
        let title = info
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("Item #{}", id.0));
        let gold = info.map(|i| i.gold).unwrap_or(0);
        let desc = info
            .map(|i| i.plaintext.clone())
            .filter(|s| !s.trim().is_empty());
        let icon = self.bv_lookup_icon(info.map(|i| i.icon_url.as_str()), true);

        let parts: Vec<(String, u32, Option<Arc<RenderImage>>)> = info
            .map(|i| {
                i.from
                    .iter()
                    .filter_map(|pid| {
                        let p = self.catalog.items.get(pid)?;
                        let p_icon = self.bv_lookup_icon(Some(p.icon_url.as_str()), true);
                        Some((p.name.clone(), p.gold, p_icon))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let parts_sum: u32 = parts.iter().map(|(_, g, _)| *g).sum();
        let combine_cost = gold.saturating_sub(parts_sum);

        div()
            .w(px(296.0))
            .rounded(px(8.0))
            .bg(c(PATYNA_POPUP_BG))
            .border_1()
            .border_color(patyna_popup_border())
            .p(px(13.0))
            .shadow(vec![BoxShadow {
                color: black_a(0.62),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .when_some(icon, |el, im| {
                        el.child(
                            img(im)
                                .w(px(32.0))
                                .h(px(32.0))
                                .rounded(px(5.0))
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(14.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(title),
                    )
                    .when(gold > 0, |el| {
                        el.child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(12.0))
                                .text_color(c(PATYNA_TIER_S_PLUS))
                                .child(format!("{}g", fmt_int(gold))),
                        )
                    }),
            )
            .when_some(desc, |el, text| {
                el.child(
                    div()
                        .font_family(FONT_SANS)
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(c(PATYNA_TEXT_NUM))
                        .child(text),
                )
            })
            .when(!parts.is_empty(), |el| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(patyna_border())
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(parts.into_iter().map(|(pname, pgold, picon)| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .text_size(px(11.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .when_some(picon, |row, im| {
                                    row.child(
                                        img(im)
                                            .w(px(20.0))
                                            .h(px(20.0))
                                            .rounded(px(3.0))
                                            .object_fit(ObjectFit::Cover),
                                    )
                                })
                                .child(div().flex_1().truncate().child(pname))
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(11.0))
                                        .text_color(c(PATYNA_TEXT_NUM))
                                        .child(format!("{}g", fmt_int(pgold))),
                                )
                        }))
                        .child(
                            div()
                                .pt(px(2.0))
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(11.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child("Combine")
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(11.0))
                                        .text_color(c(PATYNA_TIER_S_PLUS))
                                        .child(format!("{}g", fmt_int(combine_cost))),
                                ),
                        ),
                )
            })
            .into_any_element()
    }

    /// Rich Patyna tooltip for a rune or shard, showing what rune it will replace when inactive.
    pub(super) fn bv_rune_tooltip(
        &self,
        rune_id: RuneId,
        fallback_name: &str,
        fallback_desc: &str,
        replaced_id: Option<RuneId>,
    ) -> AnyElement {
        let info = self.catalog.runes.get(&rune_id);
        let name = info
            .map(|r| r.name.clone())
            .unwrap_or_else(|| fallback_name.to_string());
        let desc = info
            .map(|r| r.short_desc.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| fallback_desc.to_string());
        let icon = self.bv_lookup_icon(info.map(|r| r.icon_url.as_str()), false);

        let replaced_meta = replaced_id.map(|rid| {
            let r_info = self.catalog.runes.get(&rid);
            let r_name = r_info
                .map(|r| r.name.clone())
                .or_else(|| {
                    SHARD_ROWS
                        .iter()
                        .flatten()
                        .find(|(id, _, _)| *id == rid)
                        .map(|(_, label, _)| (*label).to_string())
                })
                .unwrap_or_else(|| format!("Rune #{}", rid.0));
            let r_icon = self.bv_lookup_icon(r_info.map(|r| r.icon_url.as_str()), false);
            (r_name, r_icon)
        });

        div()
            .w(px(292.0))
            .rounded(px(8.0))
            .bg(c(PATYNA_POPUP_BG))
            .border_1()
            .border_color(patyna_popup_border())
            .p(px(13.0))
            .shadow(vec![BoxShadow {
                color: black_a(0.62),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .when_some(icon, |el, im| {
                        el.child(
                            img(im)
                                .w(px(30.0))
                                .h(px(30.0))
                                .object_fit(ObjectFit::Contain),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(14.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(name),
                    ),
            )
            .when(!desc.is_empty(), |el| {
                el.child(
                    div()
                        .font_family(FONT_SANS)
                        .text_size(px(12.0))
                        .line_height(px(17.0))
                        .text_color(c(PATYNA_TEXT_NUM))
                        .child(desc),
                )
            })
            .when_some(replaced_meta, |el, (r_name, r_icon)| {
                el.child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(patyna_border())
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .text_size(px(11.5))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child("Replaces")
                        .when_some(r_icon, |row, im| {
                            row.child(
                                img(im)
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .object_fit(ObjectFit::Contain),
                            )
                        })
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(r_name),
                        ),
                )
            })
            .into_any_element()
    }

    /// Clean borderless V3/V5 rune icon: active runes are full brightness and crisp;
    /// inactive runes are gently dimmed; changed runes show a subtle 2px mint underline.
    pub(super) fn bv_rune_icon(
        &self,
        rune: &RuneInfo,
        size: f32,
        selected: bool,
        changed: bool,
    ) -> AnyElement {
        let lookup = self
            .image_cache
            .get_or_request_uncropped(&rune.icon_url, &self.rt);
        let draw_sz = if selected { size } else { size * 0.88 };
        let inner: AnyElement = match lookup {
            ImageLookup::Ready(render_img) => img(render_img)
                .w(px(draw_sz))
                .h(px(draw_sz))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            _ => div()
                .w(px(draw_sz))
                .h(px(draw_sz))
                .rounded_full()
                .bg(c(PATYNA_SURFACE))
                .flex()
                .items_center()
                .justify_center()
                .font_family(FONT_MONO)
                .text_size(px(9.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child(rune.name.chars().take(2).collect::<String>())
                .into_any_element(),
        };

        div()
            .relative()
            .w(px(size))
            .h(px(size))
            .flex()
            .items_center()
            .justify_center()
            .opacity(if selected { 1.0 } else { 0.44 })
            .hover(|s| s.opacity(1.0))
            .child(inner)
            .when(selected && changed, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(-4.0))
                        .left(px((size - 16.0).max(4.0) * 0.5))
                        .w(px(16.0_f32.min(size * 0.55)))
                        .h(px(2.0))
                        .rounded(px(1.0))
                        .bg(c(PATYNA_ACCENT)),
                )
            })
            .into_any_element()
    }

    pub(super) fn bv_style_icon(&self, style_id: u32, size: f32) -> AnyElement {
        let url = style_icon_url(style_id);
        let (_, hex, _) = style_meta(style_id);
        match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
            ImageLookup::Ready(render_img) => img(render_img)
                .w(px(size))
                .h(px(size))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            _ => div()
                .w(px(size))
                .h(px(size))
                .rounded(px(4.0))
                .bg(c_alpha(hex, 0.25))
                .into_any_element(),
        }
    }

    pub(super) fn bv_section_head(&self, title: &str, right: Option<AnyElement>) -> AnyElement {
        div()
            .h(px(42.0))
            .px(px(16.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(15.5))
                    .text_color(c(PATYNA_TEXT_PRIMARY))
                    .child(title.to_string()),
            )
            .when_some(right, |el, r| el.child(r))
            .into_any_element()
    }

    /// Patyna 13-bar segmented win-rate meter (center bar slightly taller at 50% midpoint).
    pub(super) fn bv_wr_meter(&self, wr: f32) -> AnyElement {
        let lit = ((wr - 45.0) * 1.3).round().clamp(0.0, 13.0) as usize;
        div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .children((0..13).map(|i| {
                let h = if i == 6 { 14.0 } else { 10.0 };
                div().w(px(3.0)).h(px(h)).rounded(px(1.0)).bg(if i < lit {
                    c(PATYNA_ACCENT)
                } else {
                    c(PATYNA_HOVER)
                })
            }))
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
        let key = champ.as_ref().map(|c| c.key.clone());
        let icon_url = champ.as_ref().map(|c| c.icon_url.clone());

        let build = self.champ_build.clone();
        let is_loading = self.champ_loading || build.is_none();
        let is_pinned = self.config.favorite_champions.contains(&cid);
        let is_ranked = self.mode == GameMode::RankedSolo;
        let mode = self.mode;
        let active_role = build.as_ref().and_then(|b| b.role).or(cur.role);

        // Layout metrics aligned 1:1 with Patyna Tier List geometry
        let show_valleys = vp_w >= 1400.0;
        let geom = patyna_backdrop_geometry(vp_w);
        let pad = if show_valleys {
            0.0
        } else if vp_w > 1010.0 {
            24.0
        } else if vp_w > 840.0 {
            18.0
        } else {
            14.0
        };
        let compact = vp_w < 1080.0;
        let wide = vp_w >= 1400.0;

        let choice_list = build.as_ref().map(build_choices).unwrap_or_default();
        let selected_choice_idx = if self.champ_selected_core_idx < choice_list.len() {
            self.champ_selected_core_idx
        } else {
            0
        };

        // Lookup champion tier & ban rate from loaded Tier List entries when available
        let tl_match = self
            .tl_model
            .entries
            .iter()
            .find(|e| e.champion_id == cid && (active_role.is_none() || e.role == active_role))
            .or_else(|| self.tl_model.entries.iter().find(|e| e.champion_id == cid));
        let champ_tier = tl_match.map(|e| e.tier).unwrap_or_else(|| {
            let wr = build.as_ref().map(|b| b.win_rate).unwrap_or(50.0);
            if wr >= 52.5 {
                Tier::SPlus
            } else if wr >= 51.3 {
                Tier::S
            } else if wr >= 50.3 {
                Tier::A
            } else if wr >= 49.4 {
                Tier::B
            } else {
                Tier::C
            }
        });
        let ban_rate = tl_match.map(|e| e.ban_rate);

        let build_patch = build
            .as_ref()
            .map(|b| b.patch.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| self.catalog.patch.clone());

        // ── Masthead over Patyna landscape ──
        let masthead = self.bv_render_masthead(
            cid,
            &name,
            icon_url.as_deref(),
            champ_tier,
            active_role,
            mode,
            is_ranked,
            is_pinned,
            &build_patch,
            geom.mast_h,
            pad,
            compact,
            cx,
        );

        // ── Sheet Toolbar (.tools) ──
        let has_augments = build.as_ref().is_some_and(|b| !b.augments.is_empty());
        let mut tab_list: Vec<(ChampionTab, &'static str)> = vec![
            (ChampionTab::Overview, "Overview"),
            (ChampionTab::Items, "Items"),
        ];
        if is_ranked {
            tab_list.push((ChampionTab::Matchups, "Matchups"));
        }
        if has_augments {
            tab_list.push((ChampionTab::Augments, "Augments"));
        }
        let cur_tab = if self.champ_comparing_original
            || (!is_ranked && self.champ_tab == ChampionTab::Matchups)
            || (!has_augments && self.champ_tab == ChampionTab::Augments)
        {
            ChampionTab::Overview
        } else {
            self.champ_tab
        };

        let toolbar = self.bv_render_toolbar(
            build.as_ref(),
            &tab_list,
            cur_tab,
            active_role,
            vp_w < 1210.0,
            cx,
        );

        // ── Stats strip (.stats) ──
        let stats_strip = build.as_ref().map(|b| {
            let total_games = b.analytics.total_games;
            let right_context = if is_ranked {
                format!("Global · {}", self.champ_min_rank.label())
            } else {
                format!("Global · {}", mode_label(mode))
            };
            div()
                .min_h(px(46.0))
                .px(px(18.0))
                .py(px(8.0))
                .bg(c(PATYNA_SURFACE))
                .border_b_1()
                .border_color(patyna_border())
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(if compact { 16.0 } else { 26.0 }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(10.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child("WIN RATE"),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(13.5))
                                .text_color(patyna_wr_tone(b.win_rate))
                                .child(fmt_pct(b.win_rate)),
                        )
                        .when(!compact, |el| el.child(self.bv_wr_meter(b.win_rate))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(10.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child("PICK"),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(13.0))
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(fmt_pct(b.pick_rate)),
                        ),
                )
                .when_some(ban_rate.filter(|_| is_ranked), |el, br| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.5))
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child("BAN"),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(13.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY))
                                    .child(fmt_pct(br)),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(10.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child("GAMES"),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(13.0))
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(if total_games > 0 {
                                    fmt_int(total_games)
                                } else {
                                    "—".into()
                                }),
                        ),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(11.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(right_context),
                )
        });

        // ── Matchup Context Banner (.lane4) ──
        let opponent_banner = if cur_tab == ChampionTab::Overview {
            self.champ_selected_opponent.and_then(|opp_id| {
                let b = build.as_ref()?;
                let matchup = b.matchups.iter().find(|m| m.opponent_id == opp_id)?;
                let opp_name = self.catalog.champion_name(opp_id);
                let opp_icon = self.catalog.champion_icon(opp_id);
                let choice_label = choice_list
                    .get(selected_choice_idx)
                    .map(|ch| ch.label)
                    .unwrap_or("Recommended");
                let note = matchup_tactical_note(&opp_name, matchup, choice_label);
                let role_for_open = b.role.or(active_role);
                let good = matchup.win_rate >= 50.0;
                Some(
                    div()
                        .px(px(18.0))
                        .py(px(10.0))
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(c(0x10352B), 0.0),
                            linear_color_stop(c(0x0D201D), 1.0),
                        ))
                        .border_b_1()
                        .border_color(patyna_border())
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            opp_icon,
                            &opp_name,
                            28.0,
                            5.0,
                            patyna_frame(),
                            true,
                            true,
                        ))
                        .child(
                            div()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(13.0))
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(format!("vs {opp_name}")),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(12.0))
                                .text_color(if good {
                                    c(PATYNA_ACCENT)
                                } else {
                                    c(PATYNA_TIER_S_PLUS)
                                })
                                .child(format!("{} WR", fmt_pct(matchup.win_rate))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .pl(px(12.0))
                                .border_l_1()
                                .border_color(patyna_border())
                                .text_size(px(12.5))
                                .text_color(c(PATYNA_TEXT_NUM))
                                .child(note),
                        )
                        .child(
                            div()
                                .id("bv-lane-open-opp")
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(4.0))
                                .cursor_pointer()
                                .font_size_11_5()
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .hover(|s| s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_champion(opp_id, role_for_open, None, cx);
                                }))
                                .child(format!("Open {opp_name} ↗")),
                        )
                        .child(
                            div()
                                .id("bv-lane-clear-opp")
                                .w(px(26.0))
                                .h(px(26.0))
                                .rounded(px(4.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .hover(|s| s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.select_build_opponent(None, cx);
                                }))
                                .child(
                                    svg()
                                        .path("diff/icon-x.svg")
                                        .size(px(14.0))
                                        .text_color(c(PATYNA_TEXT_SECONDARY)),
                                ),
                        ),
                )
            })
        } else {
            None
        };

        // ── Tab Body ──
        let tab_body: AnyElement = if is_loading {
            div()
                .flex_1()
                .py(px(96.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("Loading build…")
                .into_any_element()
        } else {
            let build_ref = build.as_ref().unwrap();
            match cur_tab {
                ChampionTab::Overview => self.bv_render_overview(
                    overview::OverviewRenderCtx {
                        build: build_ref,
                        choices: &choice_list,
                        selected_idx: selected_choice_idx,
                        champ_key: key.as_deref(),
                        compact,
                        wide,
                        comparing: self.champ_comparing_original,
                    },
                    cx,
                ),
                ChampionTab::Items => self.bv_render_items_tab(build_ref, compact, wide, cx),
                ChampionTab::Matchups => self.bv_render_matchups_tab(build_ref, active_role, cx),
                ChampionTab::Augments => self.bv_render_augments_tab(build_ref),
            }
        };

        // ── Build Action Footer (status, undo/redo, compare original, shortcuts) ──
        let action_footer = self.bv_render_action_footer(pad, compact, cx);

        let comparing = self.champ_comparing_original;
        let overview = cur_tab == ChampionTab::Overview;
        let sheet = div()
            .when(overview, |el| {
                let height = if wide { 590.0 } else { 552.0 };
                el.max_h(px(
                    height + if opponent_banner.is_some() { 56.0 } else { 0.0 }
                ))
            })
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(pad))
            .rounded(px(8.0))
            .bg(c(PATYNA_BASE))
            .border_1()
            .border_color(if comparing {
                c(PATYNA_ACCENT)
            } else {
                patyna_frame()
            })
            .shadow(vec![BoxShadow {
                color: black_a(0.32),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(28.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .flex()
            .flex_col()
            .child(toolbar)
            .when_some(stats_strip, |el, st| el.child(st))
            .when_some(opponent_banner, |el, ban| el.child(ban))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .rounded_b(px(7.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .id("champ-scroll-region")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.champ_scroll)
                            .flex()
                            .flex_col()
                            .child(tab_body),
                    )
                    .child(Scrollbar::vertical(&self.champ_scroll)),
            );

        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(PATYNA_BASE))
            .flex()
            .justify_center()
            // Unified animated Patyna landscape spanning the entire masthead & side margins
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(self.patyna_backdrop.clone()),
            )
            // Keep the landscape full bleed while bounding the reading width.
            .child(
                div()
                    .relative()
                    .h_full()
                    .min_h_0()
                    .w(px(overview::column_width(vp_w, pad, overview)))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(masthead)
                    .child(sheet)
                    .child(action_footer),
            );

        // Mode selector popover modal (kept clean & Patyna-styled)
        if self.champ_mode_menu_open {
            root = root.child(self.bv_render_mode_dialog(mode, cx));
        }

        root.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn bv_render_masthead(
        &self,
        cid: diff_types::ChampionId,
        name: &str,
        icon_url: Option<&str>,
        tier: Tier,
        active_role: Option<Role>,
        mode: GameMode,
        is_ranked: bool,
        is_pinned: bool,
        patch: &str,
        mast_h: f32,
        pad: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let portrait_sz = if compact {
            62.0
        } else if mast_h >= 150.0 {
            86.0
        } else {
            74.0
        };
        let title_sz = if compact {
            32.0
        } else if mast_h >= 150.0 {
            48.0
        } else {
            40.0
        };
        let tier_hex = patyna_tier_hex(tier);
        let role_str = active_role
            .map(|r| role_label(r).to_uppercase())
            .unwrap_or_else(|| mode_label(mode).to_uppercase());
        let meta_line = if is_ranked {
            format!("{role_str}  ·  RANKED SOLO  ·  {patch}")
        } else {
            format!("{}  ·  {patch}", mode_label(mode).to_uppercase())
        };

        div()
            .relative()
            .h(px(mast_h))
            .w_full()
            .flex_shrink_0()
            .px(px(pad))
            .flex()
            .items_center()
            .gap(px(16.0))
            // Champion portrait + identity (click opens champion finder)
            .child(
                div()
                    .id("champ-identity")
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_palette(crate::models::PaletteMode::Find, window, cx);
                    }))
                    .child(game_icon(
                        &self.image_cache,
                        &self.rt,
                        icon_url,
                        name,
                        portrait_sz,
                        8.0,
                        c_alpha(PATYNA_BASE, 0.0),
                        true,
                        true,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child(meta_line),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(title_sz))
                                            .line_height(px(title_sz))
                                            .text_color(c(PATYNA_TEXT_PRIMARY))
                                            .child(name.to_string()),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(if compact { 20.0 } else { 24.0 }))
                                            .text_color(c(tier_hex))
                                            .child(tier_label(tier)),
                                    )
                                    .child(
                                        svg()
                                            .path("diff/icon-chevron-down.svg")
                                            .size(px(16.0))
                                            .text_color(c(PATYNA_TEXT_SECONDARY)),
                                    ),
                            ),
                    ),
            )
            // Pin button
            .child(
                div()
                    .id("champ-pin-btn")
                    .w(px(32.0))
                    .h(px(32.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(is_pinned, |el| {
                        el.bg(c_alpha(PATYNA_ACCENT, 0.14))
                            .border_1()
                            .border_color(c_alpha(PATYNA_ACCENT, 0.45))
                    })
                    .when(!is_pinned, |el| {
                        el.bg(c_alpha(PATYNA_SURFACE, 0.85))
                            .border_1()
                            .border_color(patyna_border())
                            .hover(|s| s.bg(c(PATYNA_HOVER)).border_color(patyna_frame()))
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
                            .size(px(15.0))
                            .text_color(if is_pinned {
                                c(PATYNA_ACCENT)
                            } else {
                                c(PATYNA_TEXT_SECONDARY)
                            }),
                    ),
            )
            .into_any_element()
    }

    fn bv_render_toolbar(
        &self,
        build: Option<&ChampionBuild>,
        tab_list: &[(ChampionTab, &'static str)],
        cur_tab: ChampionTab,
        active_role: Option<Role>,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = self.mode;
        let is_ranked = mode == GameMode::RankedSolo;
        let cid = self.nav.current().champion_id;
        let back = div()
            .id("champ-back-btn")
            .size(px(30.0))
            .rounded(px(5.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(|s| s.bg(c(PATYNA_HOVER)))
            .tooltip(|window, cx| {
                Tooltip::element(|_, _| filter_hint("Back to Tier List")).build(window, cx)
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.navigate(crate::models::AppTab::TierList, None, None, cx);
            }))
            .child(
                svg()
                    .path("diff/icon-arrow-left.svg")
                    .size(px(16.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            );

        let roles = is_ranked.then(|| {
            div()
                .h(px(34.0))
                .px(px(3.0))
                .rounded(px(5.0))
                .bg(c(PATYNA_SURFACE))
                .flex()
                .items_center()
                .flex_shrink_0()
                .children(ROLES_FIVE.into_iter().map(|role| {
                    let selected = active_role == Some(role);
                    div()
                        .id(SharedString::from(format!("bv-role-{role:?}")))
                        .w(px(if compact { 25.0 } else { 30.0 }))
                        .h(px(28.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(selected, |s| s.bg(c(PATYNA_RAISED)))
                        .when(!selected, |s| s.hover(|s| s.bg(c(PATYNA_HOVER))))
                        .tooltip(move |window, cx| {
                            Tooltip::element(move |_, _| filter_hint(role_label(role)))
                                .build(window, cx)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_champion(cid, Some(role), Some(mode), cx);
                        }))
                        .child(
                            svg()
                                .path(role_icon_path(role))
                                .size(px(15.0))
                                .text_color(c(if selected {
                                    PATYNA_ACCENT
                                } else {
                                    PATYNA_TEXT_SECONDARY
                                })),
                        )
                }))
        });
        let mode_control = div()
            .id("champ-mode-btn")
            .h(px(34.0))
            .px(px(10.0))
            .rounded(px(5.0))
            .bg(c(PATYNA_SURFACE))
            .flex()
            .items_center()
            .gap(px(7.0))
            .cursor_pointer()
            .font_family(FONT_SANS)
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_size(px(12.5))
            .text_color(c(PATYNA_TEXT_PRIMARY))
            .hover(|s| s.bg(c(PATYNA_HOVER)))
            .tooltip(move |window, cx| {
                Tooltip::element(move |_, _| filter_hint(mode_label(mode))).build(window, cx)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.champ_opponent_menu_open = false;
                this.champ_rank_menu_open = false;
                this.champ_skill_popup_pinned = false;
                this.champ_mode_menu_open = !this.champ_mode_menu_open;
                cx.notify();
            }))
            .child(
                svg()
                    .path(mode_icon_path(mode))
                    .size(px(15.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            )
            .when(!compact || !is_ranked, |el| el.child(mode_label(mode)))
            .child(
                svg()
                    .path("diff/icon-chevron-down.svg")
                    .size(px(13.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            );
        let tabs_el = div()
            .h_full()
            .flex()
            .items_center()
            .gap(px(if compact { 12.0 } else { 20.0 }))
            .children(tab_list.iter().map(|&(tab, label)| {
                let active = cur_tab == tab;
                div()
                    .id(SharedString::from(format!("bv-tab-{label}")))
                    .relative()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(13.5))
                    .when(active, |el| el.text_color(c(PATYNA_ACCENT)))
                    .when(!active, |el| {
                        el.text_color(c(PATYNA_TEXT_SECONDARY))
                            .hover(|s| s.text_color(c(PATYNA_ACCENT)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.champ_comparing_original {
                            this.champ_comparing_original = false;
                        }
                        this.champ_tab = tab;
                        this.champ_skill_popup_pinned = false;
                        this.champ_skill_popup_hovered = false;
                        cx.notify();
                    }))
                    .child(label)
                    .when(active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom(px(0.0))
                                .h(px(2.5))
                                .bg(c(PATYNA_ACCENT)),
                        )
                    })
            }));

        // Minimum rank dropdown (#rank5)
        let rank_control = if is_ranked {
            let active_rank = self.champ_min_rank;
            let open = self.champ_rank_menu_open;
            Some(
                div()
                    .relative()
                    .child(
                        div()
                            .id("bv-rank-trigger")
                            .h(px(34.0))
                            .px(px(11.0))
                            .rounded(px(5.0))
                            .bg(if open {
                                c(PATYNA_HOVER)
                            } else {
                                c(PATYNA_SURFACE)
                            })
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.champ_opponent_menu_open = false;
                                this.champ_mode_menu_open = false;
                                this.champ_skill_popup_pinned = false;
                                this.champ_rank_menu_open = !this.champ_rank_menu_open;
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path(active_rank.crest_path())
                                    .size(px(16.0))
                                    .text_color(c(active_rank.color_hex())),
                            )
                            .child(active_rank.label())
                            .child(
                                svg()
                                    .path("diff/icon-chevron-down.svg")
                                    .size(px(13.0))
                                    .text_color(c(PATYNA_TEXT_SECONDARY)),
                            ),
                    )
                    .when(open, |el| {
                        el.child(
                            deferred(
                                div()
                                    .id("bv-rank-popover")
                                    .absolute()
                                    .top(px(40.0))
                                    .right_0()
                                    .w(px(184.0))
                                    .p(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(c(PATYNA_POPUP_BG))
                                    .border_1()
                                    .border_color(patyna_popup_border())
                                    .shadow(vec![BoxShadow {
                                        color: black_a(0.65),
                                        offset: point(px(0.0), px(12.0)),
                                        blur_radius: px(28.0),
                                        spread_radius: px(0.0),
                                        inset: false,
                                    }])
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .children(BUILD_RANKS.into_iter().map(|rank| {
                                        let sel = rank == active_rank;
                                        div()
                                            .id(SharedString::from(format!("bv-rank-{rank:?}")))
                                            .h(px(30.0))
                                            .px(px(9.0))
                                            .rounded(px(5.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .cursor_pointer()
                                            .font_size_12()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .when(sel, |r| {
                                                r.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT))
                                            })
                                            .when(!sel, |r| {
                                                r.text_color(c(PATYNA_TEXT_PRIMARY)).hover(|s| {
                                                    s.bg(c(PATYNA_HOVER))
                                                        .text_color(c(PATYNA_TEXT_PRIMARY))
                                                })
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.select_build_rank(rank, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path(rank.crest_path())
                                                    .size(px(15.0))
                                                    .text_color(c(rank.color_hex())),
                                            )
                                            .child(div().flex_1().child(rank.label()))
                                            .when(sel, |r| {
                                                r.child(
                                                    svg()
                                                        .path("diff/icon-check.svg")
                                                        .size(px(13.0))
                                                        .text_color(c(PATYNA_ACCENT)),
                                                )
                                            })
                                    })),
                            )
                            .with_priority(3),
                        )
                    }),
            )
        } else {
            None
        };

        // Lane opponent (`vs`) searchable popover
        let opponent_control = if is_ranked {
            let opp_id = self.champ_selected_opponent;
            let opp_name = opp_id.map(|id| self.catalog.champion_name(id));
            let opp_icon = opp_id.and_then(|id| self.catalog.champion_icon(id));
            let open = self.champ_opponent_menu_open;
            let query = normalize_query(self.champ_opponent_search.trim());
            let matchups: Vec<_> = build
                .map(|b| {
                    b.matchups
                        .iter()
                        .filter(|m| {
                            query.is_empty()
                                || normalize_query(&self.catalog.champion_name(m.opponent_id))
                                    .contains(&query)
                        })
                        .take(10)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            Some(
                div()
                    .relative()
                    .child(
                        div()
                            .id("bv-opponent-trigger")
                            .h(px(34.0))
                            .w(px(162.0))
                            .px(px(11.0))
                            .rounded(px(5.0))
                            .bg(if open {
                                c(PATYNA_HOVER)
                            } else {
                                c(PATYNA_SURFACE)
                            })
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.champ_opponent_menu_open {
                                    this.champ_opponent_menu_open = false;
                                    cx.notify();
                                } else {
                                    this.open_opponent_menu(window, cx);
                                }
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child("vs"),
                            )
                            .when_some(opp_name.clone(), |el, oname| {
                                el.child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    opp_icon,
                                    &oname,
                                    18.0,
                                    3.0,
                                    c_alpha(PATYNA_BASE, 0.0),
                                    true,
                                    true,
                                ))
                                .child(div().min_w_0().truncate().child(oname))
                            })
                            .when(opp_name.is_none(), |el| el.child("All champions"))
                            .child(div().flex_1())
                            .child(
                                svg()
                                    .path("diff/icon-chevron-down.svg")
                                    .size(px(13.0))
                                    .flex_shrink_0()
                                    .text_color(c(PATYNA_TEXT_SECONDARY)),
                            ),
                    )
                    .when(open, |el| {
                        el.child(
                            deferred(
                                div()
                                    .id("bv-opponent-popover")
                                    .absolute()
                                    .top(px(40.0))
                                    .right_0()
                                    .w(px(252.0))
                                    .p(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(c(PATYNA_POPUP_BG))
                                    .border_1()
                                    .border_color(patyna_popup_border())
                                    .shadow(vec![BoxShadow {
                                        color: black_a(0.65),
                                        offset: point(px(0.0), px(12.0)),
                                        blur_radius: px(28.0),
                                        spread_radius: px(0.0),
                                        inset: false,
                                    }])
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .h(px(34.0))
                                            .px(px(9.0))
                                            .rounded(px(5.0))
                                            .bg(c(PATYNA_BASE))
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
                                                div().flex_1().min_w_0().child(
                                                    Input::new(&self.champ_opponent_input)
                                                        .appearance(false)
                                                        .bordered(false)
                                                        .focus_bordered(false)
                                                        .h(px(28.0)),
                                                ),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .when(
                                                query.is_empty()
                                                    || "all champions".contains(&query),
                                                |list| {
                                                    let sel = opp_id.is_none();
                                                    list.child(
                                                        div()
                                                            .id("bv-opp-opt-all")
                                                            .h(px(34.0))
                                                            .px(px(9.0))
                                                            .rounded(px(5.0))
                                                            .flex()
                                                            .items_center()
                                                            .justify_between()
                                                            .cursor_pointer()
                                                            .font_size_12_5()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(if sel {
                                                                c(PATYNA_ACCENT)
                                                            } else {
                                                                c(PATYNA_TEXT_PRIMARY)
                                                            })
                                                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.select_build_opponent(
                                                                        None, cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child("All champions")
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(px(10.5))
                                                                    .text_color(c(
                                                                        PATYNA_TEXT_SECONDARY,
                                                                    ))
                                                                    .child("Clear"),
                                                            ),
                                                    )
                                                },
                                            )
                                            .children(matchups.iter().map(|m| {
                                                let mid = m.opponent_id;
                                                let mname = self.catalog.champion_name(mid);
                                                let micon = self.catalog.champion_icon(mid);
                                                let sel = opp_id == Some(mid);
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "bv-opp-opt-{}",
                                                        mid.0
                                                    )))
                                                    .h(px(36.0))
                                                    .px(px(9.0))
                                                    .rounded(px(5.0))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(9.0))
                                                    .cursor_pointer()
                                                    .font_size_12_5()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(if sel {
                                                        c(PATYNA_ACCENT)
                                                    } else {
                                                        c(PATYNA_TEXT_PRIMARY)
                                                    })
                                                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.select_build_opponent(Some(mid), cx);
                                                    }))
                                                    .child(game_icon(
                                                        &self.image_cache,
                                                        &self.rt,
                                                        micon,
                                                        &mname,
                                                        24.0,
                                                        4.0,
                                                        c_alpha(PATYNA_BASE, 0.0),
                                                        true,
                                                        true,
                                                    ))
                                                    .child(div().flex_1().truncate().child(mname))
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(px(11.0))
                                                            .text_color(patyna_wr_tone(m.win_rate))
                                                            .child(format!(
                                                                "{} WR",
                                                                fmt_pct(m.win_rate)
                                                            )),
                                                    )
                                            }))
                                            .when(matchups.is_empty() && !query.is_empty(), |l| {
                                                l.child(
                                                    div()
                                                        .py(px(14.0))
                                                        .flex()
                                                        .justify_center()
                                                        .text_size(px(12.0))
                                                        .text_color(c(PATYNA_TEXT_SECONDARY))
                                                        .child("No matching opponent"),
                                                )
                                            }),
                                    ),
                            )
                            .with_priority(3),
                        )
                    }),
            )
        } else {
            None
        };

        // Import / Sync CTA (V5 subdued Patyna mint style)
        let import_btn = build.map(|b| {
            let is_mayhem = matches!(b.mode, GameMode::AramMayhem);
            let done = if is_mayhem {
                self.champ_imported_build
            } else {
                self.champ_synced_runes
            };
            let busy = if is_mayhem {
                self.champ_importing_build
            } else {
                self.champ_importing_runes
            };
            let label = if busy {
                if is_mayhem {
                    "Importing…"
                } else {
                    "Syncing…"
                }
            } else if done {
                if is_mayhem { "Imported" } else { "Synced" }
            } else if is_mayhem {
                "Import build"
            } else {
                "Sync runes"
            };

            div()
                .id(if is_mayhem {
                    "bv-import-build-btn"
                } else {
                    "bv-sync-btn"
                })
                .h(px(34.0))
                .px(px(13.0))
                .rounded(px(5.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.5))
                .when(done, |el| {
                    el.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT))
                })
                .when(!done, |el| {
                    el.bg(c(PATYNA_IMPORT_BG))
                        .text_color(c(PATYNA_ACCENT))
                        .hover(|s| s.bg(c(PATYNA_ACCENT)).text_color(c(PATYNA_BASE)))
                })
                .when(busy, |el| el.opacity(0.65))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.champ_comparing_original {
                        return;
                    }
                    if is_mayhem {
                        if !this.champ_importing_build {
                            this.import_active_champion_build(cx);
                        }
                    } else if !this.champ_importing_runes {
                        this.import_active_champion_runes(cx);
                    }
                }))
                .child(
                    svg()
                        .path(if done {
                            "diff/icon-check.svg"
                        } else {
                            "diff/icon-download.svg"
                        })
                        .size(px(14.0))
                        .text_color(c(PATYNA_ACCENT)),
                )
                .child(label)
        });

        div()
            .h(px(56.0))
            .w_full()
            .flex_shrink_0()
            .px(px(18.0))
            .rounded_t(px(7.0))
            .bg(c(PATYNA_RAISED))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(if compact { 6.0 } else { 9.0 }))
            .child(back)
            .child(tabs_el)
            .child(div().flex_1())
            .when_some(roles, |el, roles| el.child(roles))
            .child(mode_control)
            .when_some(rank_control, |el, r| el.child(r))
            .when_some(opponent_control, |el, o| el.child(o))
            .when_some(import_btn, |el, b| el.child(b))
            .into_any_element()
    }

    fn bv_render_action_footer(
        &self,
        pad: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let diff_count = self.champ_diff_count();
        let comparing = self.champ_comparing_original;
        let can_undo = !self.champ_undo_stack.is_empty();
        let can_redo = !self.champ_redo_stack.is_empty();

        let status_label = if comparing {
            "Original setup".to_string()
        } else if diff_count > 0 {
            format!(
                "{diff_count} change{}",
                if diff_count == 1 { "" } else { "s" }
            )
        } else {
            "Default setup".to_string()
        };

        let kbd_chip = |text: &'static str| {
            div()
                .px(px(5.0))
                .py(px(1.5))
                .rounded(px(3.0))
                .bg(c(PATYNA_SURFACE))
                .font_family(FONT_MONO)
                .text_size(px(10.0))
                .text_color(c(PATYNA_TEXT_NUM))
                .child(text)
        };

        div()
            .px(px(pad))
            .py(px(10.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(14.0))
            .font_family(FONT_SANS)
            .text_size(px(12.0))
            .text_color(c(PATYNA_TEXT_SECONDARY))
            // Status indicator (diamond dot when customized)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(if diff_count > 0 || comparing {
                        c(PATYNA_ACCENT)
                    } else {
                        c(PATYNA_TEXT_SECONDARY)
                    })
                    .when(diff_count > 0 && !comparing, |el| {
                        el.child(
                            div()
                                .w(px(6.0))
                                .h(px(6.0))
                                .rounded(px(1.0))
                                .bg(c(PATYNA_ACCENT)),
                        )
                    })
                    .child(status_label),
            )
            // Undo / Redo buttons
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id("bv-undo-btn")
                            .w(px(28.0))
                            .h(px(26.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(can_undo, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.champ_undo(cx);
                                    }))
                            })
                            .when(!can_undo, |el| el.opacity(0.32))
                            .child(
                                svg()
                                    .path("diff/icon-undo.svg")
                                    .size(px(14.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY)),
                            ),
                    )
                    .child(
                        div()
                            .id("bv-redo-btn")
                            .w(px(28.0))
                            .h(px(26.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(can_redo, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.champ_redo(cx);
                                    }))
                            })
                            .when(!can_redo, |el| el.opacity(0.32))
                            .child(
                                svg()
                                    .path("diff/icon-redo.svg")
                                    .size(px(14.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY)),
                            ),
                    ),
            )
            .child(div().flex_1())
            // Compare original button OR quiet keyboard hint
            .when(diff_count > 0 || comparing, |el| {
                el.child(
                    div()
                        .id("bv-compare-btn")
                        .h(px(28.0))
                        .px(px(9.0))
                        .rounded(px(5.0))
                        .bg(if comparing {
                            c(PATYNA_SURFACE)
                        } else {
                            c_alpha(PATYNA_BASE, 0.0)
                        })
                        .hover(|s| s.bg(c(PATYNA_SURFACE)))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(PATYNA_ACCENT))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.champ_comparing_original {
                                this.champ_comparing_original = false;
                                this.champ_compare_space_held = false;
                            } else if this.champ_diff_count() > 0 {
                                this.champ_comparing_original = true;
                            }
                            cx.notify();
                        }))
                        .child(if comparing {
                            "Back to my setup"
                        } else {
                            "Compare original"
                        })
                        .child(kbd_chip("Space")),
                )
            })
            .when(diff_count == 0 && !comparing && !compact, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(11.5))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(kbd_chip("1"))
                        .child(kbd_chip("2"))
                        .child(kbd_chip("3"))
                        .child("Switch build")
                        .child(div().ml(px(6.0)).child(kbd_chip("/")))
                        .child("Opponent")
                        .child(div().ml(px(6.0)).child(kbd_chip("D")))
                        .child("Swap D/F"),
                )
            })
            .child(
                div()
                    .id("bv-shortcuts-btn")
                    .h(px(28.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .hover(|s| s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_ACCENT)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_dialog = Some(ActiveDialog::Shortcuts);
                        cx.notify();
                    }))
                    .child(kbd_chip("?"))
                    .child("Shortcuts"),
            )
            .into_any_element()
    }

    fn bv_render_mode_dialog(&self, mode: GameMode, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().flex().flex_col().gap(px(4.0));
        for m in MODES {
            let active = mode == m;
            list = list.child(
                div()
                    .id(SharedString::from(format!("bv-mode-{}", mode_label(m))))
                    .w_full()
                    .px(px(10.0))
                    .py(px(10.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(13.0))
                    .text_color(if active {
                        c(PATYNA_ACCENT)
                    } else {
                        c(PATYNA_TEXT_PRIMARY)
                    })
                    .when(active, |el| el.bg(c(PATYNA_SURFACE)))
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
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
                            .text_color(if active {
                                c(PATYNA_ACCENT)
                            } else {
                                c(PATYNA_TEXT_SECONDARY)
                            }),
                    )
                    .child(div().flex_1().child(mode_label(m)))
                    .when(active, |el| {
                        el.child(
                            svg()
                                .path("diff/icon-check.svg")
                                .size(px(15.0))
                                .text_color(c(PATYNA_ACCENT)),
                        )
                    }),
            );
        }

        div()
            .id("bv-mode-backdrop")
            .absolute()
            .inset_0()
            .bg(c_alpha(0x04100D, 0.72))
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
                    .w(px(380.0))
                    .max_w_full()
                    .p(px(18.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(patyna_popup_border())
                    .bg(c(PATYNA_POPUP_BG))
                    .shadow(vec![BoxShadow {
                        color: black_a(0.65),
                        offset: point(px(0.0), px(14.0)),
                        blur_radius: px(36.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb(px(14.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(18.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY))
                                    .child("Game mode"),
                            )
                            .child(
                                div()
                                    .id("bv-mode-close")
                                    .p(px(5.0))
                                    .rounded(px(5.0))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.champ_mode_menu_open = false;
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-x.svg")
                                            .size(px(15.0))
                                            .text_color(c(PATYNA_TEXT_SECONDARY)),
                                    ),
                            ),
                    )
                    .child(list),
            )
            .into_any_element()
    }
}

trait DivFontExt: Sized {
    fn font_size_11_5(self) -> Self;
    fn font_size_12(self) -> Self;
    fn font_size_12_5(self) -> Self;
}

impl<T: Styled> DivFontExt for T {
    fn font_size_11_5(self) -> Self {
        self.text_size(px(11.5))
    }

    fn font_size_12(self) -> Self {
        self.text_size(px(12.0))
    }

    fn font_size_12_5(self) -> Self {
        self.text_size(px(12.5))
    }
}

pub(super) fn make_rune_listener(
    rune_id: RuneId,
    slot_idx: usize,
    is_secondary: bool,
    cx: &mut Context<DiffDesktopShell>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        if this.champ_comparing_original {
            return;
        }
        let Some(b) = this.active_build_for_editor() else {
            return;
        };
        let base = b.runes.selected_perk_ids.clone();
        let sub_id = b.runes.sub_style_id;
        let current = this.champ_custom_perks.clone().unwrap_or(base);
        let sub_list = this.catalog.runes_by_style.get(&sub_id).map(Vec::as_slice);
        let next = apply_rune_selection(&current, sub_list, slot_idx, is_secondary, rune_id);
        if next == current {
            return;
        }
        this.champ_push_undo();
        this.champ_custom_perks = Some(next);
        this.champ_synced_runes = false;
        this.champ_imported_build = false;
        this.draft_sheet_synced = false;
        cx.notify();
    })
}
