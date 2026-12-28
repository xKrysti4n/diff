//! Stage 2.1 — Champion Builds View (`ChampionView.tsx` + `BuildAnalyticsSection.tsx` + `DESIGN.md`).
//! Features Bayer 4x4 regional hero splash dithering, 13 Runeterra regional side valleys,
//! compact interactive Rune Matrix, Item Progression, 1-18 Skill Grid, 2x2 Diversity Grid,
//! Items Matrix (2|3|4|5) with cross-highlighting, Matchups, ARAM Mayhem Augments,
//! Favorites pinning, and 1-click LCU Runes/Spells import.

use diff_graphics::{ImageLookup, champion_region_profile};
use diff_types::{ChampionBuild, GameMode, ItemId, RuneId, SkillKey};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0, SURFACE_1,
    SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, TEXT_STAT,
    black_a, border_high, border_line, border_seam, c, c_alpha, delta_tone, dither_rule, game_icon,
    rarity_hex, rune_style_hex, rune_style_name, tier_hex, tooltip_card, white_a, wr_tone,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, MouseButton, ObjectFit, SharedString, deferred, div, img,
    point, px, relative, svg,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;

use crate::data::{
    MODES, fmt_compact_games, fmt_delta, fmt_int, fmt_pct, mode_icon_path, mode_label,
    role_display, role_icon_path, strip_html, tier_label,
};
use crate::models::{
    AppTab, ChampionTab, MatchupSort, PaletteMode, SHARD_ROWS, build_item_sets_for_size,
    compute_skill_priority, filter_and_sort_matchups, split_rune_style_rows,
};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    fn render_item_tile(
        &self,
        item_id: ItemId,
        size_px: f32,
        highlighted: bool,
        dimmed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let info = self.catalog.items.get(&item_id);
        let name = info
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("Item #{}", item_id.0));
        let gold_sub = info
            .filter(|i| i.gold > 0)
            .map(|i| format!("{}g", fmt_int(i.gold)));
        let desc = info
            .map(|i| strip_html(&i.plaintext))
            .filter(|s| !s.is_empty());
        let url = info.map(|i| i.icon_url.as_str());
        let tip_icon = url.and_then(|u| match self.image_cache.get_or_request_uncropped(u, &self.rt) {
            ImageLookup::Ready(im) => Some(im),
            _ => None,
        });
        let border = if highlighted {
            c(self.active_accent_hex())
        } else {
            border_high()
        };

        div()
            .id(SharedString::from(format!("champ-item-{}-{size_px}", item_id.0)))
            .cursor_pointer()
            .when(dimmed, |el| el.opacity(0.32))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let next = if *hovered { Some(item_id) } else { None };
                if this.champ_hovered_item != next {
                    this.champ_hovered_item = next;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.champ_locked_item = if this.champ_locked_item == Some(item_id) {
                    None
                } else {
                    Some(item_id)
                };
                cx.notify();
            }))
            .tooltip(move |window, cx| {
                let n = name.clone();
                let g = gold_sub.clone();
                let d = desc.clone();
                let ic = tip_icon.clone();
                Tooltip::element(move |_, _| tooltip_card(n.clone(), g.clone(), d.clone(), ic.clone()))
                    .build(window, cx)
            })
            .child(game_icon(
                &self.image_cache,
                &self.rt,
                url,
                info.map(|i| i.name.as_str()).unwrap_or("IT"),
                size_px,
                8.0,
                border,
                false,
                true,
            ))
            .into_any_element()
    }

    fn render_rune_matrix(&self, build: &ChampionBuild, cx: &mut Context<Self>) -> AnyElement {
        let active_perks: Vec<RuneId> = self
            .champ_custom_perks
            .clone()
            .unwrap_or_else(|| build.runes.selected_perk_ids.clone());
        let primary_id = build.runes.primary_style_id;
        let sub_id = build.runes.sub_style_id;
        let primary_hex = rune_style_hex(primary_id);
        let sub_hex = rune_style_hex(sub_id);

        let primary_runes = self
            .catalog
            .runes_by_style
            .get(&primary_id)
            .cloned()
            .unwrap_or_default();
        let sub_runes = self
            .catalog
            .runes_by_style
            .get(&sub_id)
            .cloned()
            .unwrap_or_default();
        let (keystones, primary_tiers) = split_rune_style_rows(&primary_runes);
        let (_, sub_tiers) = split_rune_style_rows(&sub_runes);

        let render_rune_node = |rune: &diff_types::RuneInfo,
                                slot_idx: usize,
                                active: bool,
                                sz: f32,
                                ring_hex: u32,
                                cx: &mut Context<Self>| {
            let rid = rune.id;
            let rname = rune.name.clone();
            let rdesc = strip_html(&rune.short_desc);
            let url = rune.icon_url.as_str();
            let tip_icon = match self.image_cache.get_or_request_uncropped(url, &self.rt) {
                ImageLookup::Ready(im) => Some(im),
                _ => None,
            };
            div()
                .id(SharedString::from(format!("rune-{slot_idx}-{}", rid.0)))
                .cursor_pointer()
                .when(!active, |el| el.opacity(0.32).hover(|s| s.opacity(0.75)))
                .tooltip(move |window, cx| {
                    let n = rname.clone();
                    let d = if rdesc.is_empty() { None } else { Some(rdesc.clone()) };
                    let ic = tip_icon.clone();
                    Tooltip::element(move |_, _| tooltip_card(n.clone(), None, d.clone(), ic.clone()))
                        .build(window, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ref b) = this.champ_build {
                        let mut perks = this
                            .champ_custom_perks
                            .clone()
                            .unwrap_or_else(|| b.runes.selected_perk_ids.clone());
                        while perks.len() <= slot_idx {
                            perks.push(rid);
                        }
                        perks[slot_idx] = rid;
                        this.champ_custom_perks = Some(perks);
                        this.champ_synced_runes = false;
                        cx.notify();
                    }
                }))
                .child(game_icon(
                    &self.image_cache,
                    &self.rt,
                    Some(url),
                    &rune.name,
                    sz,
                    999.0,
                    if active { c(ring_hex) } else { white_a(0.14) },
                    false,
                    true,
                ))
        };

        div()
            .rounded(px(12.0))
            .bg(c(SURFACE_1))
            .border_1()
            .border_color(border_line())
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            // Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("RUNE MATRIX"),
                    )
                    .when(self.champ_custom_perks.is_some(), |el| {
                        el.child(
                            div()
                                .id("rune-reset-btn")
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_size(px(11.0))
                                .text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.champ_custom_perks = None;
                                    this.champ_synced_runes = false;
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("diff/icon-rotate.svg")
                                        .size(px(11.0))
                                        .text_color(c(TEXT_SECONDARY)),
                                )
                                .child("Reset"),
                        )
                    }),
            )
            // Compact Primary + Secondary + Shards columns (no horizontal void)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(20.0))
                    // Primary tree
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.5))
                                    .text_color(c(primary_hex))
                                    .child(rune_style_name(primary_id)),
                            )
                            // Keystones row
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .children(keystones.iter().map(|r| {
                                        let active = active_perks.first() == Some(&r.id);
                                        render_rune_node(r, 0, active, 40.0, primary_hex, cx)
                                    })),
                            )
                            // 3 minor rows
                            .children(primary_tiers.iter().enumerate().map(|(row_i, row)| {
                                let slot = row_i + 1;
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .children(row.iter().map(|r| {
                                        let active = active_perks.get(slot) == Some(&r.id)
                                            || active_perks.contains(&r.id);
                                        render_rune_node(r, slot, active, 32.0, primary_hex, cx)
                                    }))
                            })),
                    )
                    // Hairline separator
                    .child(div().w(px(1.0)).h(px(186.0)).bg(border_seam()))
                    // Secondary tree + 3x3 Stat Shards
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.5))
                                    .text_color(c(sub_hex))
                                    .child(rune_style_name(sub_id)),
                            )
                            .children(sub_tiers.iter().enumerate().map(|(row_i, row)| {
                                let slot = 4 + (row_i % 2);
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .children(row.iter().map(|r| {
                                        let active = active_perks.contains(&r.id);
                                        render_rune_node(r, slot, active, 30.0, sub_hex, cx)
                                    }))
                            }))
                            // 3x3 Stat Shards
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .pt(px(8.0))
                                    .border_t_1()
                                    .border_color(border_seam())
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .children(SHARD_ROWS.iter().enumerate().map(|(r_i, row)| {
                                        let slot = 6 + r_i;
                                        let chosen = active_perks.get(slot).copied();
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .children(row.iter().map(|&(sid, label, short)| {
                                                let active = chosen == Some(sid);
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "shard-{r_i}-{}",
                                                        sid.0
                                                    )))
                                                    .w(px(30.0))
                                                    .h(px(22.0))
                                                    .rounded_full()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .cursor_pointer()
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(9.5))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .when(active, |el| {
                                                        el.bg(c_alpha(ACCENT_GOLD, 0.20))
                                                            .border_1()
                                                            .border_color(c(ACCENT_GOLD))
                                                            .text_color(c(ACCENT_GOLD))
                                                    })
                                                    .when(!active, |el| {
                                                        el.bg(c(SURFACE_2))
                                                            .border_1()
                                                            .border_color(border_line())
                                                            .text_color(c(TEXT_MUTED))
                                                            .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                                                    })
                                                    .tooltip(move |window, cx| {
                                                        Tooltip::element(move |_, _| {
                                                            tooltip_card(
                                                                label.to_string(),
                                                                Some("Stat Shard".into()),
                                                                None,
                                                                None,
                                                            )
                                                        })
                                                        .build(window, cx)
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(ref b) = this.champ_build {
                                                            let mut perks = this
                                                                .champ_custom_perks
                                                                .clone()
                                                                .unwrap_or_else(|| {
                                                                    b.runes.selected_perk_ids.clone()
                                                                });
                                                            while perks.len() <= slot {
                                                                perks.push(sid);
                                                            }
                                                            perks[slot] = sid;
                                                            this.champ_custom_perks = Some(perks);
                                                            this.champ_synced_runes = false;
                                                            cx.notify();
                                                        }
                                                    }))
                                                    .child(short)
                                            }))
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_skill_grid(&self, build: &ChampionBuild) -> AnyElement {
        let priority = compute_skill_priority(&build.skill_order);
        let accent = self.active_accent_hex();

        div()
            .rounded(px(12.0))
            .bg(c(SURFACE_1))
            .border_1()
            .border_color(border_line())
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("SKILL ORDER (1–18)"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .children(priority.iter().enumerate().map(|(i, &sk)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .when(i > 0, |el| {
                                        el.child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(c(TEXT_DIM))
                                                .child("›"),
                                        )
                                    })
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .bg(c_alpha(accent, if i == 0 { 0.20 } else { 0.08 }))
                                            .border_1()
                                            .border_color(c_alpha(accent, if i == 0 { 0.55 } else { 0.22 }))
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(11.0))
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(format!("{sk:?}")),
                                    )
                            })),
                    ),
            )
            // Level numbers header
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .child(div().w(px(32.0)).flex_shrink_0())
                    .children((1..=18).map(|lvl| {
                        div()
                            .flex_1()
                            .flex()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(9.5))
                            .text_color(c(TEXT_DIM))
                            .child(lvl.to_string())
                    })),
            )
            // Q / W / E / R rows
            .children([SkillKey::Q, SkillKey::W, SkillKey::E, SkillKey::R].into_iter().map(|sk| {
                let url = self.catalog.ability_icon_url(build.champion_id, sk);
                let is_r = sk == SkillKey::R;
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .child(
                        div()
                            .w(px(32.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                url.as_deref(),
                                &format!("{sk:?}"),
                                24.0,
                                5.0,
                                border_high(),
                                false,
                                true,
                            )),
                    )
                    .children((0..18).map(|lvl_idx| {
                        let leveled = build.skill_order.get(lvl_idx) == Some(&sk);
                        div()
                            .flex_1()
                            .h(px(22.0))
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(10.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .when(leveled, |el| {
                                let col = if is_r { 0xfacc15 } else { accent };
                                el.bg(c_alpha(col, 0.24))
                                    .border_1()
                                    .border_color(c_alpha(col, 0.65))
                                    .text_color(c(col))
                                    .child(format!("{sk:?}"))
                            })
                            .when(!leveled, |el| el.bg(c(SURFACE_2)))
                    }))
            }))
            .into_any_element()
    }

    fn render_champion_overview(&self, build: &ChampionBuild, cx: &mut Context<Self>) -> AnyElement {
        let highlight = self.champ_locked_item.or(self.champ_hovered_item);
        let accent = self.active_accent_hex();

        let core_choices = &build.analytics.core_sets;
        let active_core_items: Vec<ItemId> = core_choices
            .get(self.champ_selected_core_idx)
            .map(|set| set.items.iter().map(|i| i.item_id).collect())
            .unwrap_or_else(|| build.items.core.clone());

        let spell_options = if !build.analytics.summoner_spells.is_empty() {
            build.analytics.summoner_spells.iter().take(3).cloned().collect()
        } else {
            vec![diff_types::SpellPairStat {
                spells: build.summoner_spells,
                win_rate: build.win_rate,
                pick_rate: 100.0,
                games: build.analytics.total_games,
            }]
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            // Top Split: Left Core Build Selector Rail + Right Runes & Progression
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(14.0))
                    // Left Build Selector Rail
                    .child(
                        div()
                            .w(px(248.0))
                            .flex_shrink_0()
                            .rounded(px(12.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .p(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(10.5))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("EMERALD+ CORE BUILDS"),
                            )
                            .children(if core_choices.is_empty() {
                                vec![
                                    div()
                                        .p(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(c(SURFACE_2))
                                        .border_1()
                                        .border_color(c_alpha(accent, 0.45))
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(12.0))
                                                        .text_color(c(TEXT_PRIMARY))
                                                        .child("Standard Core"),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(FONT_MONO)
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(12.0))
                                                        .text_color(wr_tone(build.win_rate))
                                                        .child(fmt_pct(build.win_rate)),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .children(
                                                    build
                                                        .items
                                                        .core
                                                        .iter()
                                                        .take(3)
                                                        .map(|&id| self.render_item_tile(id, 30.0, false, false, cx)),
                                                ),
                                        )
                                        .into_any_element(),
                                ]
                            } else {
                                core_choices
                                    .iter()
                                    .take(5)
                                    .enumerate()
                                    .map(|(idx, set)| {
                                        let active = idx == self.champ_selected_core_idx;
                                        let label = match idx {
                                            0 => "Most Popular",
                                            1 => "High Win Rate",
                                            _ => "Alternative",
                                        };
                                        div()
                                            .id(SharedString::from(format!("core-choice-{idx}")))
                                            .p(px(10.0))
                                            .rounded(px(8.0))
                                            .cursor_pointer()
                                            .border_1()
                                            .when(active, |el| {
                                                el.bg(c(SURFACE_2))
                                                    .border_color(c_alpha(accent, 0.55))
                                            })
                                            .when(!active, |el| {
                                                el.bg(white_a(0.015))
                                                    .border_color(border_seam())
                                                    .hover(|s| s.bg(c(SURFACE_2)))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.champ_selected_core_idx = idx;
                                                cx.notify();
                                            }))
                                            .flex()
                                            .flex_col()
                                            .gap(px(7.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .text_size(px(11.5))
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(if active {
                                                                c(TEXT_PRIMARY)
                                                            } else {
                                                                c(TEXT_SECONDARY)
                                                            })
                                                            .child(label),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_size(px(12.0))
                                                            .text_color(wr_tone(set.win_rate))
                                                            .child(fmt_pct(set.win_rate)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(5.0))
                                                            .children(set.items.iter().take(4).map(|st| {
                                                                self.render_item_tile(
                                                                    st.item_id, 28.0, false, false, cx,
                                                                )
                                                            })),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(px(10.5))
                                                            .text_color(c(TEXT_LOW))
                                                            .child(fmt_compact_games(set.games)),
                                                    ),
                                            )
                                            .into_any_element()
                                    })
                                    .collect()
                            }),
                    )
                    // Right Active Build Sheet: Runes + Item Progression + Skill Grid
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(14.0))
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(14.0))
                                    .child(self.render_rune_matrix(build, cx))
                                    // Item Progression Panel
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .rounded(px(12.0))
                                            .bg(c(SURFACE_1))
                                            .border_1()
                                            .border_color(border_line())
                                            .p(px(14.0))
                                            .flex()
                                            .flex_col()
                                            .gap(px(12.0))
                                            .child(
                                                div()
                                                    .font_family(FONT_SANS)
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(10.5))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .child("ITEM PROGRESSION"),
                                            )
                                            // Starter + Boots row
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(18.0))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .text_size(px(10.5))
                                                                    .text_color(c(TEXT_LOW))
                                                                    .child("Starter"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .children(build.items.starter.iter().map(
                                                                        |&id| {
                                                                            self.render_item_tile(
                                                                                id,
                                                                                34.0,
                                                                                highlight == Some(id),
                                                                                false,
                                                                                cx,
                                                                            )
                                                                        },
                                                                    )),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap(px(6.0))
                                                            .child(
                                                                div()
                                                                    .text_size(px(10.5))
                                                                    .text_color(c(TEXT_LOW))
                                                                    .child("Boots"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .children(build.items.boots.iter().take(2).map(
                                                                        |&id| {
                                                                            self.render_item_tile(
                                                                                id,
                                                                                34.0,
                                                                                highlight == Some(id),
                                                                                false,
                                                                                cx,
                                                                            )
                                                                        },
                                                                    )),
                                                            ),
                                                    ),
                                            )
                                            // Core Build Path
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(10.5))
                                                            .text_color(c(TEXT_LOW))
                                                            .child("Core Build"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(7.0))
                                                            .children(
                                                                active_core_items
                                                                    .iter()
                                                                    .enumerate()
                                                                    .map(|(i, &id)| {
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .gap(px(7.0))
                                                                            .when(i > 0, |el| {
                                                                                el.child(
                                                                                    div()
                                                                                        .text_size(px(12.0))
                                                                                        .text_color(c(TEXT_DIM))
                                                                                        .child("→"),
                                                                                )
                                                                            })
                                                                            .child(self.render_item_tile(
                                                                                id,
                                                                                40.0,
                                                                                highlight == Some(id),
                                                                                false,
                                                                                cx,
                                                                            ))
                                                                    }),
                                                            ),
                                                    ),
                                            )
                                            // Situational / Late options
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(6.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(10.5))
                                                            .text_color(c(TEXT_LOW))
                                                            .child("Situational"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .children(
                                                                build.items.situational.iter().take(4).map(
                                                                    |&id| {
                                                                        self.render_item_tile(
                                                                            id,
                                                                            34.0,
                                                                            highlight == Some(id),
                                                                            false,
                                                                            cx,
                                                                        )
                                                                    },
                                                                ),
                                                            ),
                                                    ),
                                            ),
                                    ),
                            )
                            .child(self.render_skill_grid(build)),
                    ),
            )
            // Diversity Strip: Summoner Spells & Boots win rates
            .child(
                div()
                    .flex()
                    .items_stretch()
                    .gap(px(14.0))
                    // Summoner Spells Card
                    .child(
                        div()
                            .flex_1()
                            .rounded(px(12.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(10.5))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("SUMMONER SPELLS"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(14.0))
                                    .children(spell_options.into_iter().map(|sp| {
                                        let s1 = self.catalog.summoner_spells.get(&sp.spells[0]);
                                        let s2 = self.catalog.summoner_spells.get(&sp.spells[1]);
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .p(px(8.0))
                                            .rounded(px(8.0))
                                            .bg(c(SURFACE_2))
                                            .border_1()
                                            .border_color(border_seam())
                                            .child(game_icon(
                                                &self.image_cache,
                                                &self.rt,
                                                s1.map(|x| x.icon_url.as_str()),
                                                "S1",
                                                28.0,
                                                6.0,
                                                border_high(),
                                                false,
                                                true,
                                            ))
                                            .child(game_icon(
                                                &self.image_cache,
                                                &self.rt,
                                                s2.map(|x| x.icon_url.as_str()),
                                                "S2",
                                                28.0,
                                                6.0,
                                                border_high(),
                                                false,
                                                true,
                                            ))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_size(px(12.0))
                                                            .text_color(wr_tone(sp.win_rate))
                                                            .child(fmt_pct(sp.win_rate)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(px(10.0))
                                                            .text_color(c(TEXT_LOW))
                                                            .child(format!(
                                                                "{} PR · {}",
                                                                fmt_pct(sp.pick_rate),
                                                                fmt_compact_games(sp.games)
                                                            )),
                                                    ),
                                            )
                                    })),
                            ),
                    )
                    // Boots Diversity Card
                    .child(
                        div()
                            .flex_1()
                            .rounded(px(12.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .p(px(14.0))
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(10.5))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("BOOTS DIVERSITY"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .children(
                                        build
                                            .analytics
                                            .boots
                                            .iter()
                                            .filter_map(|b| b.item_id.map(|id| (id, b)))
                                            .take(4)
                                            .map(|(id, stat)| {
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .gap(px(4.0))
                                                    .p(px(8.0))
                                                    .rounded(px(8.0))
                                                    .bg(c(SURFACE_2))
                                                    .border_1()
                                                    .border_color(border_seam())
                                                    .child(self.render_item_tile(
                                                        id,
                                                        30.0,
                                                        highlight == Some(id),
                                                        false,
                                                        cx,
                                                    ))
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_size(px(11.0))
                                                            .text_color(wr_tone(stat.win_rate))
                                                            .child(fmt_pct(stat.win_rate)),
                                                    )
                                                    .child(
                                                        div()
                                                            .font_family(FONT_MONO)
                                                            .text_size(px(9.5))
                                                            .text_color(c(TEXT_LOW))
                                                            .child(fmt_pct(stat.pick_rate)),
                                                    )
                                            }),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_champion_items_matrix(&self, build: &ChampionBuild, cx: &mut Context<Self>) -> AnyElement {
        let sets = build_item_sets_for_size(build, self.champ_set_size);
        let highlight = self.champ_locked_item.or(self.champ_hovered_item);
        let slot_rows: [(&str, &[diff_types::ItemSlotStat]); 5] = [
            ("ITEM 1", &build.analytics.item_1),
            ("ITEM 2", &build.analytics.item_2),
            ("ITEM 3", &build.analytics.item_3),
            ("ITEM 4", &build.analytics.item_4),
            ("ITEM 5", &build.analytics.item_5),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            // Set size tabs (2 | 3 | 4 | 5) + Reset lock button
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .p(px(3.0))
                            .rounded(px(9.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .children([2usize, 3, 4, 5].into_iter().map(|sz| {
                                let active = self.champ_set_size == sz;
                                div()
                                    .id(SharedString::from(format!("set-size-{sz}")))
                                    .h(px(28.0))
                                    .px(px(12.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .font_family(FONT_MONO)
                                    .when(active, |el| {
                                        el.bg(c(TEXT_PRIMARY))
                                            .text_color(c(SURFACE_0))
                                            .font_weight(gpui::FontWeight::BOLD)
                                    })
                                    .when(!active, |el| {
                                        el.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.bg(white_a(0.06)).text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.champ_set_size = sz;
                                        cx.notify();
                                    }))
                                    .child(format!("{sz} Items"))
                            })),
                    )
                    .when(self.champ_locked_item.is_some(), |el| {
                        el.child(
                            div()
                                .id("clear-item-lock")
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(c(SURFACE_2))
                                .border_1()
                                .border_color(border_high())
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(11.5))
                                .text_color(c(TEXT_PRIMARY))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.champ_locked_item = None;
                                    cx.notify();
                                }))
                                .child("Clear highlight"),
                        )
                    }),
            )
            // Item Sets row
            .child(
                div()
                    .rounded(px(12.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_line())
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("ITEM SETS (HOVER OR CLICK ITEM TO CROSS-HIGHLIGHT)"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_stretch()
                            .gap(px(10.0))
                            .overflow_hidden()
                            .children(sets.iter().take(6).map(|set| {
                                let matches_hi = highlight
                                    .map(|hi| set.items.iter().any(|s| s.item_id == hi))
                                    .unwrap_or(true);
                                div()
                                    .flex_1()
                                    .min_w(px(130.0))
                                    .p(px(10.0))
                                    .rounded(px(9.0))
                                    .bg(c(SURFACE_2))
                                    .border_1()
                                    .border_color(if highlight.is_some() && matches_hi {
                                        c_alpha(self.active_accent_hex(), 0.65)
                                    } else {
                                        border_seam()
                                    })
                                    .when(!matches_hi, |el| el.opacity(0.35))
                                    .flex()
                                    .flex_col()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .children(set.items.iter().map(|st| {
                                                self.render_item_tile(
                                                    st.item_id,
                                                    28.0,
                                                    highlight == Some(st.item_id),
                                                    false,
                                                    cx,
                                                )
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(12.0))
                                                    .text_color(wr_tone(set.win_rate))
                                                    .child(fmt_pct(set.win_rate)),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(10.0))
                                                    .text_color(c(TEXT_LOW))
                                                    .child(format!(
                                                        "{} · {}",
                                                        fmt_pct(set.pick_rate),
                                                        fmt_compact_games(set.games)
                                                    )),
                                            ),
                                    )
                            })),
                    ),
            )
            // Per-Slot Item Matrix (ITEM 1..5)
            .child(
                div()
                    .rounded(px(12.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_line())
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .children(slot_rows.into_iter().take(self.champ_set_size).map(|(label, list)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .py(px(6.0))
                            .border_t_1()
                            .border_color(border_seam())
                            .child(
                                div()
                                    .w(px(66.0))
                                    .flex_shrink_0()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(label),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .children(
                                        list.iter()
                                            .filter_map(|st| st.item_id.map(|id| (id, st)))
                                            .take(6)
                                            .map(|(id, st)| {
                                                let is_hi = highlight == Some(id);
                                                let dimmed = highlight.is_some() && !is_hi;
                                                div()
                                                    .w(px(96.0))
                                                    .p(px(7.0))
                                                    .rounded(px(8.0))
                                                    .bg(c(SURFACE_2))
                                                    .border_1()
                                                    .border_color(if is_hi {
                                                        c(self.active_accent_hex())
                                                    } else {
                                                        border_seam()
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(self.render_item_tile(
                                                        id, 28.0, is_hi, dimmed, cx,
                                                    ))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_MONO)
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_size(px(11.0))
                                                                    .text_color(wr_tone(st.win_rate))
                                                                    .child(fmt_pct(st.win_rate)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(px(9.5))
                                                                    .text_color(c(TEXT_LOW))
                                                                    .child(fmt_pct(st.pick_rate)),
                                                            ),
                                                    )
                                            }),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_champion_matchups(&self, build: &ChampionBuild, cx: &mut Context<Self>) -> AnyElement {
        let filtered = filter_and_sort_matchups(
            &build.matchups,
            &self.catalog,
            &self.champ_matchup_search,
            self.champ_matchup_sort,
        );
        let role = build.role;

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .p(px(3.0))
                            .rounded(px(8.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .children([
                                (MatchupSort::Strong, "Strong against"),
                                (MatchupSort::Weak, "Weak against"),
                                (MatchupSort::Games, "Most played"),
                            ].into_iter().map(|(sort, label)| {
                                let active = self.champ_matchup_sort == sort;
                                div()
                                    .id(SharedString::from(format!("mu-sort-{sort:?}")))
                                    .h(px(27.0))
                                    .px(px(11.0))
                                    .rounded(px(5.0))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(active, |el| el.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    .when(!active, |el| {
                                        el.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.champ_matchup_sort = sort;
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    )
                    .child(
                        div()
                            .w(px(220.0))
                            .h(px(34.0))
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
                                    .size(px(13.0))
                                    .text_color(c(TEXT_LOW)),
                            )
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.champ_matchup_input)
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false)
                                        .h(px(28.0)),
                                ),
                            ),
                    ),
            )
            .child(
                div()
                    .rounded(px(12.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_line())
                    .flex()
                    .flex_col()
                    .children(filtered.into_iter().enumerate().map(|(i, mu)| {
                        let opp_name = self.catalog.champion_name(mu.opponent_id);
                        let opp_url = self.catalog.champion_icon(mu.opponent_id);
                        let opp_id = mu.opponent_id;
                        let segs = ((mu.delta.abs() / 5.0).clamp(0.1, 1.0) * 14.0).round() as usize;
                        let dcol = delta_tone(mu.delta);

                        div()
                            .id(SharedString::from(format!("mu-row-{i}-{}", opp_id.0)))
                            .h(px(54.0))
                            .px(px(14.0))
                            .when(i > 0, |el| el.border_t_1().border_color(border_seam()))
                            .hover(|s| s.bg(c(SURFACE_2)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_champion(opp_id, role, None, cx);
                            }))
                            .child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                opp_url,
                                &opp_name,
                                36.0,
                                8.0,
                                border_high(),
                                true,
                                true,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(13.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(opp_name),
                            )
                            // Stippled Bayer delta bar
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(2.0))
                                    .children((0..14).map(|s| {
                                        div()
                                            .w(px(3.0))
                                            .h(px(10.0))
                                            .rounded(px(1.0))
                                            .bg(if s < segs { dcol } else { white_a(0.08) })
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(64.0))
                                    .flex()
                                    .justify_end()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(12.5))
                                    .text_color(dcol)
                                    .child(fmt_delta(mu.delta)),
                            )
                            .child(
                                div()
                                    .w(px(62.0))
                                    .flex()
                                    .justify_end()
                                    .font_family(FONT_MONO)
                                    .text_size(px(12.0))
                                    .text_color(wr_tone(mu.win_rate))
                                    .child(fmt_pct(mu.win_rate)),
                            )
                            .child(
                                div()
                                    .w(px(74.0))
                                    .flex()
                                    .justify_end()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_LOW))
                                    .child(format!("{} g", fmt_compact_games(mu.matches))),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_champion_augments(&self, build: &ChampionBuild) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(build.augments.iter().take(18).map(|aug| {
                let info = self.catalog.augments.get(&aug.augment_id);
                let name = info
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| format!("Augment #{}", aug.augment_id.0));
                let r_hex = rarity_hex(aug.rarity);
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_line())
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
                        c_alpha(r_hex, 0.45),
                        false,
                        true,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(13.0))
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(c_alpha(r_hex, 0.14))
                                            .font_family(FONT_MONO)
                                            .text_size(px(10.0))
                                            .text_color(c(r_hex))
                                            .child(format!("{:?}", aug.rarity)),
                                    ),
                            )
                            .when_some(aug.synergy_note.clone(), |el, note| {
                                el.child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.5))
                                        .text_color(c(TEXT_SECONDARY))
                                        .child(note),
                                )
                            }),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(12.0))
                            .text_color(c(tier_hex(aug.tier)))
                            .child(tier_label(aug.tier)),
                    )
                    .child(
                        div()
                            .w(px(62.0))
                            .flex()
                            .justify_end()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(12.5))
                            .text_color(wr_tone(aug.win_rate))
                            .child(fmt_pct(aug.win_rate)),
                    )
            }))
            .into_any_element()
    }

    pub fn render_champion_screen_legacy(&mut self, vp_w: f32, cx: &mut Context<Self>) -> AnyElement {
        let cur = self.nav.current();
        let cid = cur.champion_id;
        let champ = self.catalog.champions.get(&cid).cloned();
        let name = champ
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("Champion #{}", cid.0));
        let title = champ
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_default();
        let profile = champion_region_profile(
            champ.as_ref().map(|c| c.key.as_str()),
            champ.as_ref().map(|c| c.tags.as_slice()).unwrap_or(&[]),
        );
        let accent = profile.accent_hex;
        let show_valleys = vp_w >= 1400.0;
        let center_w = if show_valleys {
            (vp_w * 0.72).clamp(1090.0, 1240.0)
        } else {
            vp_w
        };
        let gutter = if show_valleys {
            ((vp_w - center_w) * 0.5).max(0.0)
        } else {
            0.0
        };

        let valleys = if show_valleys && gutter > 16.0 {
            Some(self.ensure_region_valleys(profile.region))
        } else {
            None
        };

        // Bayer 4x4 dithered Hero Splash fetched & dithered off UI thread
        let splash_img = self.catalog.champion_splash_url(cid).and_then(|url| {
            match self.image_cache.get_or_request_dithered_splash(
                &url,
                profile.region,
                profile.cross,
                champ.as_ref().map(|c| c.key.clone()),
                &self.rt,
            ) {
                ImageLookup::Ready(im) => Some(im),
                _ => None,
            }
        });

        let is_pinned = self.config.favorite_champions.contains(&cid);
        let build = self.champ_build.clone();
        let active_role = build
            .as_ref()
            .and_then(|b| b.role)
            .or(cur.role);
        let is_aram_mode = matches!(self.mode, GameMode::AramMayhem | GameMode::Arena);

        let tabs: Vec<(ChampionTab, &str)> = if is_aram_mode {
            vec![
                (ChampionTab::Overview, "Overview"),
                (ChampionTab::Items, "Items Matrix"),
                (ChampionTab::Matchups, "Matchups"),
                (ChampionTab::Augments, "Augments"),
            ]
        } else {
            vec![
                (ChampionTab::Overview, "Overview"),
                (ChampionTab::Items, "Items Matrix"),
                (ChampionTab::Matchups, "Matchups"),
            ]
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .flex()
            .justify_center()
            // Widescreen Runeterra regional side valleys (>= 1400px)
            .when_some(valleys, |el, (west, east)| {
                el.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(gutter))
                        .overflow_hidden()
                        .child(img(west).size_full().object_fit(ObjectFit::Cover)),
                )
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .bottom_0()
                        .w(px(gutter))
                        .overflow_hidden()
                        .child(img(east).size_full().object_fit(ObjectFit::Cover)),
                )
            })
            // Center Champion Stage
            .child(
                div()
                    .relative()
                    .h_full()
                    .min_h_0()
                    .when(show_valleys, |el| el.w(px(center_w)))
                    .when(!show_valleys, |el| el.w(relative(1.0)))
                    .bg(c(SURFACE_0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    // Bayer-Dithered Cinematic Hero
                    .child(
                        div()
                            .relative()
                            .h(px(210.0))
                            .w_full()
                            .flex_shrink_0()
                            .px(px(24.0))
                            .py(px(16.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            // Bayer 4x4 dithered splash backdrop
                            .when_some(splash_img, |el, sp| {
                                el.child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .overflow_hidden()
                                        .flex()
                                        .justify_end()
                                        .items_center()
                                        .child(
                                            img(sp)
                                                .w(px(760.0))
                                                .h(px(220.0))
                                                .object_fit(ObjectFit::Cover),
                                        ),
                                )
                            })
                            // Top utility strip: Back, Switch Champion, Mode selector, Pin
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("champ-back-btn")
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .rounded(px(7.0))
                                            .bg(c_alpha(SURFACE_2, 0.90))
                                            .border_1()
                                            .border_color(border_high())
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(TEXT_PRIMARY))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.navigate(AppTab::TierList, None, None, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path("diff/icon-arrow-left.svg")
                                                    .size(px(13.0))
                                                    .text_color(c(TEXT_SECONDARY)),
                                            )
                                            .child("Tier List"),
                                    )
                                    .child(
                                        div()
                                            .id("champ-switch-btn")
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .rounded(px(7.0))
                                            .bg(c_alpha(SURFACE_2, 0.90))
                                            .border_1()
                                            .border_color(border_line())
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .text_size(px(12.0))
                                            .text_color(c(TEXT_SECONDARY))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_palette(PaletteMode::Find, window, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path("diff/icon-search.svg")
                                                    .size(px(12.5))
                                                    .text_color(c(TEXT_LOW)),
                                            )
                                            .child("Switch")
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(10.0))
                                                    .text_color(c(TEXT_DIM))
                                                    .child("Ctrl K"),
                                            ),
                                    )
                                    // Mode switcher dropdown
                                    .child(self.render_champ_mode_dropdown(cx))
                                    // Role badge
                                    .when_some(active_role, |el, r| {
                                        el.child(
                                            div()
                                                .h(px(30.0))
                                                .px(px(10.0))
                                                .rounded(px(7.0))
                                                .bg(c_alpha(SURFACE_1, 0.85))
                                                .border_1()
                                                .border_color(border_line())
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .text_size(px(12.0))
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(c(TEXT_STAT))
                                                .child(
                                                    svg()
                                                        .path(role_icon_path(r))
                                                        .size(px(15.0))
                                                        .text_color(c(accent)),
                                                )
                                                .child(role_display(r)),
                                        )
                                    })
                                    .child(div().flex_1())
                                    // Region badge
                                    .child(
                                        div()
                                            .px(px(9.0))
                                            .py(px(3.0))
                                            .rounded(px(6.0))
                                            .bg(c_alpha(SURFACE_0, 0.80))
                                            .border_1()
                                            .border_color(c_alpha(accent, 0.55))
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_size(px(10.5))
                                            .text_color(c(accent))
                                            .child(profile.region.name()),
                                    )
                                    // Favorite Pin toggle
                                    .child(
                                        div()
                                            .id("champ-pin-btn")
                                            .h(px(30.0))
                                            .px(px(10.0))
                                            .rounded(px(7.0))
                                            .bg(if is_pinned {
                                                c_alpha(accent, 0.16)
                                            } else {
                                                c_alpha(SURFACE_2, 0.90)
                                            })
                                            .border_1()
                                            .border_color(if is_pinned {
                                                c_alpha(accent, 0.48)
                                            } else {
                                                border_line()
                                            })
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .text_size(px(12.0))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(if is_pinned {
                                                c(accent)
                                            } else {
                                                c(TEXT_SECONDARY)
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_pin_champion(cid, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path("diff/icon-pin.svg")
                                                    .size(px(13.0))
                                                    .text_color(if is_pinned {
                                                        c(accent)
                                                    } else {
                                                        c(TEXT_SECONDARY)
                                                    }),
                                            )
                                            .child(if is_pinned { "Pinned" } else { "Pin" }),
                                    ),
                            )
                            // Main hero identity + KPIs + Platinum Sync Runes CTA
                            .child(
                                div()
                                    .relative()
                                    .flex()
                                    .items_end()
                                    .justify_between()
                                    .gap(px(16.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(16.0))
                                            // 64x64 Champion portrait
                                            .child(game_icon(
                                                &self.image_cache,
                                                &self.rt,
                                                champ.as_ref().map(|c| c.icon_url.as_str()),
                                                &name,
                                                64.0,
                                                12.0,
                                                c_alpha(accent, 0.65),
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
                                                            .flex()
                                                            .items_baseline()
                                                            .gap(px(10.0))
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_DISPLAY)
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_size(px(32.0))
                                                                    .line_height(px(32.0))
                                                                    .text_color(c(TEXT_PRIMARY))
                                                                    .child(name),
                                                            )
                                                            .when(!title.is_empty(), |el| {
                                                                el.child(
                                                                    div()
                                                                        .text_size(px(12.5))
                                                                        .text_color(c(TEXT_SECONDARY))
                                                                        .child(title),
                                                                )
                                                            }),
                                                    )
                                                    // Inline KPIs
                                                    .when_some(build.as_ref(), |el, b| {
                                                        el.child(
                                                            div()
                                                                .mt(px(4.0))
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(18.0))
                                                                .child(Self::hero_kpi(
                                                                    "WIN RATE",
                                                                    fmt_pct(b.win_rate),
                                                                    wr_tone(b.win_rate),
                                                                ))
                                                                .child(Self::hero_kpi(
                                                                    "PICK RATE",
                                                                    fmt_pct(b.pick_rate),
                                                                    c(TEXT_PRIMARY),
                                                                ))
                                                                .child(Self::hero_kpi(
                                                                    "MATCHES",
                                                                    fmt_compact_games(
                                                                        b.analytics.total_games,
                                                                    ),
                                                                    c(TEXT_STAT),
                                                                )),
                                                        )
                                                    }),
                                            ),
                                    )
                                    // Action buttons: Platinum Sync Runes CTA + Spells secondary
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .id("sync-spells-btn")
                                                    .h(px(34.0))
                                                    .px(px(12.0))
                                                    .rounded(px(8.0))
                                                    .bg(c_alpha(SURFACE_1, 0.88))
                                                    .border_1()
                                                    .border_color(border_high())
                                                    .hover(|s| s.bg(c(SURFACE_2)))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .text_size(px(12.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.import_active_champion_spells(cx);
                                                    }))
                                                    .child(if self.champ_importing_spells {
                                                        "Syncing…"
                                                    } else {
                                                        "Spells"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("sync-runes-btn")
                                                    .h(px(34.0))
                                                    .px(px(15.0))
                                                    .rounded(px(8.0))
                                                    .bg(if self.champ_synced_runes {
                                                        c(ACCENT_EMERALD)
                                                    } else {
                                                        c(TEXT_PRIMARY)
                                                    })
                                                    .hover(|s| s.opacity(0.92))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.0))
                                                    .text_size(px(12.5))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(c(SURFACE_0))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.import_active_champion_runes(cx);
                                                    }))
                                                    .child(
                                                        svg()
                                                            .path(if self.champ_synced_runes {
                                                                "diff/icon-check.svg"
                                                            } else {
                                                                "diff/icon-download.svg"
                                                            })
                                                            .size(px(14.0))
                                                            .text_color(c(SURFACE_0)),
                                                    )
                                                    .child(if self.champ_importing_runes {
                                                        "Syncing…"
                                                    } else if self.champ_synced_runes {
                                                        "Synced"
                                                    } else {
                                                        "Sync Runes"
                                                    }),
                                            ),
                                    ),
                            ),
                    )
                    .child(dither_rule(24.0))
                    // Sub-navigation tabs
                    .child(
                        div()
                            .px(px(24.0))
                            .py(px(10.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .children(tabs.into_iter().map(|(t, label)| {
                                let active = self.champ_tab == t;
                                div()
                                    .id(SharedString::from(format!("champ-tab-{t:?}")))
                                    .h(px(30.0))
                                    .px(px(13.0))
                                    .rounded(px(7.0))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .text_size(px(12.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(active, |el| {
                                        el.bg(c_alpha(accent, 0.14))
                                            .border_1()
                                            .border_color(c_alpha(accent, 0.42))
                                            .text_color(c(accent))
                                    })
                                    .when(!active, |el| {
                                        el.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.bg(white_a(0.05)).text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.champ_tab = t;
                                        cx.notify();
                                    }))
                                    .child(label)
                            })),
                    )
                    // Scrollable Build Content
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .when(self.champ_loading && build.is_some(), |el| el.opacity(0.65))
                            .child(
                                div()
                                    .id("champion-scroll-region")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.champ_scroll)
                                    .px(px(24.0))
                                    .pb(px(28.0))
                                    .child(match build.as_ref() {
                                        None => div()
                                            .py(px(64.0))
                                            .flex()
                                            .justify_center()
                                            .text_size(px(13.0))
                                            .text_color(c(TEXT_SECONDARY))
                                            .child("Loading champion build…")
                                            .into_any_element(),
                                        Some(b) => match self.champ_tab {
                                            ChampionTab::Overview => {
                                                self.render_champion_overview(b, cx)
                                            }
                                            ChampionTab::Items => {
                                                self.render_champion_items_matrix(b, cx)
                                            }
                                            ChampionTab::Matchups => {
                                                self.render_champion_matchups(b, cx)
                                            }
                                            ChampionTab::Augments => self.render_champion_augments(b),
                                        },
                                    }),
                            )
                            .child(Scrollbar::vertical(&self.champ_scroll)),
                    ),
            )
            .into_any_element()
    }

    fn hero_kpi(label: &'static str, value: String, color: gpui::Hsla) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .child(
                div()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(9.5))
                    .text_color(c(TEXT_MUTED))
                    .child(label),
            )
            .child(
                div()
                    .font_family(FONT_MONO)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(16.0))
                    .text_color(color)
                    .child(value),
            )
            .into_any_element()
    }

    fn render_champ_mode_dropdown(&self, cx: &mut Context<Self>) -> AnyElement {
        let is_open = self.champ_mode_menu_open;
        let active_mode = self.mode;
        div()
            .relative()
            .child(
                div()
                    .id("champ-mode-trigger")
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .bg(c_alpha(SURFACE_2, 0.90))
                    .border_1()
                    .border_color(if is_open { white_a(0.20) } else { border_line() })
                    .hover(|s| s.bg(c(SURFACE_3)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(TEXT_PRIMARY))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.champ_mode_menu_open = !this.champ_mode_menu_open;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(mode_icon_path(active_mode))
                            .size(px(14.0))
                            .text_color(c(TEXT_STAT)),
                    )
                    .child(mode_label(active_mode))
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(13.0))
                            .text_color(c(TEXT_SECONDARY)),
                    ),
            )
            .when(is_open, |el| {
                el.child(
                    deferred(
                        div()
                            .id("champ-mode-popover")
                            .absolute()
                            .top(px(36.0))
                            .left_0()
                            .min_w(px(172.0))
                            .p(px(5.0))
                            .rounded(px(10.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_high())
                            .shadow(vec![BoxShadow {
                                color: black_a(0.65),
                                offset: point(px(0.0), px(12.0)),
                                blur_radius: px(28.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(MODES.into_iter().map(|m| {
                                let sel = m == active_mode;
                                div()
                                    .id(SharedString::from(format!("champ-m-{m:?}")))
                                    .h(px(32.0))
                                    .px(px(9.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .text_size(px(12.0))
                                    .when(sel, |r| r.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    .when(!sel, |r| {
                                        r.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.champ_mode_menu_open = false;
                                        if this.mode != m {
                                            this.mode = m;
                                            if this.tl_model.select_mode(m, &this.catalog) {
                                                this.fetch_tier_list(cx);
                                            }
                                            let cur = this.nav.current();
                                            this.load_champion_build(
                                                cur.champion_id,
                                                m,
                                                cur.role,
                                                cx,
                                            );
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path(mode_icon_path(m))
                                            .size(px(14.0))
                                            .text_color(c(TEXT_STAT)),
                                    )
                                    .child(div().flex_1().child(mode_label(m)))
                            })),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }
}
