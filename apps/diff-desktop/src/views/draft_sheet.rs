//! Draft view — sticky champion dock, 3-column build sheet (Builds / Runes / Spells)
//! and Item explorer (By slot / Core sets / Early game), ported 1:1 from
//! `DraftBuildSheet.tsx` + `draftHelpers.ts` + `draft.css`.

use std::collections::HashSet;

use diff_graphics::{ImageLookup, accent_dither_overlay_image, champion_region_profile};
use diff_types::{
    ChampionBuild, ChampionId, GameMode, ItemId, ItemSetStat, ItemSlotStat, Role, RuneId, RuneInfo,
    SkillKey,
};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0,
    SURFACE_1, SURFACE_2, SURFACE_3, TEXT_LOW, TEXT_PRIMARY, TEXT_SECONDARY, c, c_alpha,
    dither_rule_accent, game_icon, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, MouseButton, SharedString, div, img, linear_color_stop, linear_gradient,
    px, relative, svg,
};

use crate::data::{fmt_int, fmt_pct, role_label, tier_label};
use crate::models::{
    DraftExplorerMode, DraftRuneTab, DraftSheetSort, DRAFT_SLOT_LABELS,
    build_draft_rune_options, compute_skill_priority, draft_slot_items, ensure_core_sets,
    map_set_to_slots, split_rune_style_rows,
};
use crate::shell::DiffDesktopShell;
use crate::views::draft_deck::{ability_icon_url, draft_style_meta, fmt_compact_draft, wr_color_draft};

const CDRAGON_STYLE_ICONS: [u32; 5] = [8000, 8100, 8200, 8300, 8400];

fn cdrag_style_icon(style_id: u32) -> String {
    let file = match style_id {
        8100 => "7200_domination.png",
        8200 => "7202_sorcery.png",
        8300 => "7203_whimsy.png",
        8400 => "7204_resolve.png",
        _ => "7201_precision.png",
    };
    format!("https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/{file}")
}

fn style_name(style_id: u32) -> &'static str {
    draft_style_meta(style_id).0
}

pub fn draft_wr_class(wr: Option<f32>, games: Option<u32>) -> gpui::Hsla {
    match wr {
        None => c(0xe4e4e7),
        Some(_) if games.is_some_and(|g| g < 5) => c(TEXT_SECONDARY),
        Some(v) => wr_color_draft(v),
    }
}

impl DiffDesktopShell {
    fn ds_item_icon(&self, id: ItemId, size: f32, radius: f32) -> AnyElement {
        let info = self.catalog.items.get(&id);
        let border = if self.champ_hovered_item == Some(id) {
            c(ACCENT_EMERALD)
        } else {
            white_a(0.17)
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

    fn ds_item_icon_el(&self, id: ItemId, size: f32, radius: f32) -> AnyElement {
        self.ds_item_icon(id, size, radius)
    }

    fn ds_rune_img(&self, rune: &RuneInfo, size: f32, lit: bool, tree_hex: u32) -> AnyElement {
        let inner = game_icon(
            &self.image_cache,
            &self.rt,
            Some(&rune.icon_url),
            &rune.name,
            size,
            size / 2.0,
            if lit {
                c(tree_hex)
            } else {
                white_a(0.14)
            },
            false,
            true,
        );
        div()
            .relative()
            .opacity(if lit { 1.0 } else { 0.42 })
            .child(inner)
            .into_any_element()
    }

    fn ds_skill_icon(&self, champ_key: Option<&str>, patch: &str, skill: SkillKey, size: f32) -> AnyElement {
        let letter = match skill {
            SkillKey::Q => "Q",
            SkillKey::W => "W",
            SkillKey::E => "E",
            SkillKey::R => "R",
        };
        let url = ability_icon_url(champ_key, patch, skill);
        if let Some(rendered) = url.as_deref().and_then(|u| {
            match self.image_cache.get_or_request_uncropped(u, &self.rt) {
                ImageLookup::Ready(img) => Some(img),
                _ => None,
            }
        }) {
            return img(rendered)
                .w(px(size))
                .h(px(size))
                .rounded(px(5.0))
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element();
        }
        div()
            .w(px(size))
            .h(px(size))
            .rounded(px(5.0))
            .bg(c(SURFACE_3))
            .border_1()
            .border_color(white_a(0.16))
            .flex()
            .items_center()
            .justify_center()
            .font_family(FONT_MONO)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(11.0))
            .text_color(c(TEXT_PRIMARY))
            .child(letter)
            .into_any_element()
    }

    pub fn render_draft_build_sheet(
        &self,
        vp_w: f32,
        root_h: f32,
        inspected_id: ChampionId,
        accent: u32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(build) = self.draft_build.as_ref() else {
            return div()
                .pt(px(24.0))
                .pb(px(40.0))
                .flex()
                .justify_center()
                .text_size(px(12.0))
                .text_color(c(TEXT_LOW))
                .child(if self.draft_build_loading {
                    "Loading build sheet…"
                } else {
                    "Select a champion from your team or Pick suggestions to preview its build."
                })
                .into_any_element();
        };
        let _ = inspected_id;
        let champ = self.catalog.champions.get(&build.champion_id).cloned();
        let champ_name = champ
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("#{}", build.champion_id.0));
        let champ_key = champ.as_ref().map(|c| c.key.clone());
        let role = build.role;

        let small = vp_w <= 1250.0;
        let gap = if small { 10.0 } else { (vp_w * 0.0135).clamp(12.0, 24.0) };
        let pad = (vp_w * 0.0165).clamp(14.0, 30.0);
        let rail_w = (vp_w * 0.152).clamp(168.0, 266.0);
        let center_w = vp_w - rail_w * 2.0;
        let scroll_inner_w = center_w - pad - (pad - 4.0).max(0.0);
        let sheet_w = scroll_inner_w;

        // ── Build sheet derived data ──
        let all_sets = ensure_core_sets(build);
        let mut available_sizes: Vec<usize> = all_sets
            .iter()
            .map(|s| s.items.len())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        available_sizes.sort_unstable();
        let mut set_size = self.draft_sheet_set_size;
        if set_size == 0 {
            set_size = if available_sizes.contains(&3) {
                3
            } else {
                available_sizes.first().copied().unwrap_or(3)
            };
        }
        let sets_for_size: Vec<ItemSetStat> = {
            let exact: Vec<ItemSetStat> = all_sets
                .iter()
                .filter(|s| s.items.len() == set_size)
                .cloned()
                .collect();
            if exact.is_empty() {
                all_sets.clone()
            } else {
                exact
            }
        };
        let sort_by = self.draft_sheet_sort;
        let mut ranked_sets: Vec<(usize, ItemSetStat)> = sets_for_size
            .iter()
            .cloned()
            .enumerate()
            .collect();
        ranked_sets.sort_by(|(_, a), (_, b)| match sort_by {
            DraftSheetSort::Win => b
                .win_rate
                .total_cmp(&a.win_rate)
                .then_with(|| b.games.cmp(&a.games)),
            DraftSheetSort::Pick => b
                .pick_rate
                .total_cmp(&a.pick_rate)
                .then_with(|| b.games.cmp(&a.games)),
        });
        let safe_set_idx = if self.draft_sheet_selected_set < sets_for_size.len() {
            self.draft_sheet_selected_set
        } else {
            0
        };
        let active_set = sets_for_size.get(safe_set_idx).cloned();

        let mut boot_candidates: Vec<ItemId> =
            build.items.boots.iter().copied().collect();
        boot_candidates.extend(build.analytics.boots.iter().filter_map(|b| b.item_id));

        let base_mapped: [Option<ItemId>; 6] = match &active_set {
            Some(set) => {
                let ids: Vec<ItemId> = set.items.iter().map(|x| x.item_id).collect();
                map_set_to_slots(&ids, &boot_candidates)
            }
            None => {
                let mut ids: Vec<ItemId> = build.items.boots.iter().take(1).copied().collect();
                ids.extend(build.items.core.iter().copied());
                map_set_to_slots(&ids, &boot_candidates)
            }
        };
        let has_custom_slots = self.draft_sheet_custom_slots.iter().any(|c| c.is_some());
        let mut active_slots = base_mapped;
        for (i, custom) in self.draft_sheet_custom_slots.iter().enumerate() {
            if let Some(v) = custom {
                active_slots[i] = *v;
            }
        }
        let active_path_ids: Vec<ItemId> = active_slots.iter().filter_map(|x| *x).collect();

        // Spell options (deduped, capped to top 3)
        let mut spell_options: Vec<diff_types::SpellPairStat> = if !build.analytics.summoner_spells.is_empty() {
            build.analytics.summoner_spells.clone()
        } else {
            vec![diff_types::SpellPairStat {
                spells: build.summoner_spells,
                win_rate: build.win_rate,
                pick_rate: 100.0,
                games: build.analytics.total_games,
            }]
        };
        {
            let mut seen = HashSet::new();
            spell_options.retain(|sp| {
                let mut s = sp.spells;
                s.sort_by_key(|x| x.0);
                seen.insert(format!("{}-{}", s[0].0, s[1].0))
            });
            spell_options.truncate(3);
        }
        let safe_spell_idx = if self.draft_sheet_spell_idx < spell_options.len() {
            self.draft_sheet_spell_idx
        } else {
            0
        };
        let active_spell_pair: Option<[diff_types::SummonerSpellId; 2]> = spell_options
            .get(safe_spell_idx)
            .map(|s| s.spells)
            .or(Some(build.summoner_spells));

        // Rune options
        let all_rune_options = build_draft_rune_options(build, &self.catalog);
        let displayed_rune_options: Vec<_> = if self.draft_sheet_rune_tab == DraftRuneTab::Recommended {
            let recs: Vec<_> = all_rune_options.iter().filter(|r| r.recommended).cloned().collect();
            if recs.is_empty() {
                all_rune_options.clone()
            } else {
                recs
            }
        } else {
            all_rune_options.clone()
        };
        let safe_rune_idx = if self.draft_sheet_rune_idx < displayed_rune_options.len() {
            self.draft_sheet_rune_idx
        } else {
            0
        };
        let active_rune_option = displayed_rune_options
            .get(safe_rune_idx)
            .cloned()
            .or_else(|| all_rune_options.first().cloned());
        let active_rune_setup: Option<diff_types::RunePageSetup> = match &active_rune_option {
            Some(opt) => {
                let mut setup = opt.setup.clone();
                if let Some(custom) = &self.draft_sheet_custom_perks {
                    setup.selected_perk_ids = custom.clone();
                }
                Some(setup)
            }
            None => Some(build.runes.clone()),
        };
        let primary_style_id = active_rune_setup
            .as_ref()
            .map(|s| s.primary_style_id)
            .unwrap_or(8100);
        let sub_style_id = active_rune_setup
            .as_ref()
            .map(|s| s.sub_style_id)
            .unwrap_or(8200);
        let split_style = |style_id: u32| -> (Vec<RuneInfo>, Vec<Vec<RuneInfo>>) {
            let mut list = self
                .catalog
                .runes_by_style
                .get(&style_id)
                .cloned()
                .unwrap_or_default();
            list.sort_by_key(|r| r.id.0);
            split_rune_style_rows(&list)
        };
        let (primary_keystones, primary_tiers) = split_style(primary_style_id);
        let (_, sub_tiers) = split_style(sub_style_id);
        let selected_perks: Vec<RuneId> = active_rune_setup
            .as_ref()
            .map(|s| s.selected_perk_ids.clone())
            .unwrap_or_default();
        let primary_selected: HashSet<RuneId> = selected_perks.iter().take(4).copied().collect();
        let sub_selected: HashSet<RuneId> = selected_perks.iter().skip(4).take(2).copied().collect();
        let shard_perks: Vec<RuneId> = selected_perks.iter().skip(6).take(3).copied().collect();

        // Starting items
        let starting_sets: Vec<ItemSetStat> = if !build.analytics.starting_sets.is_empty() {
            build.analytics.starting_sets.clone()
        } else {
            vec![ItemSetStat {
                items: build
                    .items
                    .starter
                    .iter()
                    .map(|id| diff_types::ItemStack { item_id: *id, count: 1 })
                    .collect(),
                win_rate: build.win_rate,
                pick_rate: 100.0,
                games: build.analytics.total_games,
                with_boots: false,
            }]
        };
        let safe_start_idx = if self.draft_sheet_start_idx < starting_sets.len() {
            self.draft_sheet_start_idx
        } else {
            0
        };
        let is_support = role == Some(Role::Support) || build.role == Some(Role::Support);
        let start_display_ids = |set: &ItemSetStat| -> Vec<ItemId> {
            let mut raw: Vec<ItemId> = Vec::new();
            for st in &set.items {
                for _ in 0..st.count.clamp(1, 2) {
                    raw.push(st.item_id);
                }
            }
            if is_support && !raw.contains(&ItemId(3865)) {
                raw.insert(0, ItemId(3865));
            }
            raw
        };
        let active_start_ids: Vec<ItemId> = starting_sets
            .get(safe_start_idx)
            .map(&start_display_ids)
            .unwrap_or_else(|| {
                if is_support {
                    vec![ItemId(3865)]
                } else {
                    build.items.starter.clone()
                }
            });
        let situational_ids: Vec<ItemId> = build
            .items
            .situational
            .iter()
            .copied()
            .filter(|id| !active_path_ids.contains(id))
            .take(3)
            .collect();
        let skill_priority = compute_skill_priority(&build.skill_order);

        // Item explorer derived
        let recent_custom_item: Option<ItemId> = self
            .draft_sheet_custom_slots
            .iter()
            .rev()
            .find_map(|c| match c {
                Some(Some(id)) => Some(*id),
                _ => None,
            });
        let matching_sets_count = recent_custom_item
            .map(|id| {
                ranked_sets
                    .iter()
                    .filter(|(_, s)| s.items.iter().any(|i| i.item_id == id))
                    .count()
            })
            .unwrap_or(0);
        let mut short_variants: Vec<(usize, ItemSetStat)> = ranked_sets.iter().take(4).cloned().collect();
        if !has_custom_slots
            && !short_variants.iter().any(|(idx, _)| *idx == safe_set_idx)
        {
            if let Some(found) = ranked_sets.iter().find(|(idx, _)| *idx == safe_set_idx) {
                if let Some(last) = short_variants.last_mut() {
                    *last = found.clone();
                }
            }
        }
        let filtered_core_sets: Vec<(usize, ItemSetStat)> = match self.draft_sheet_contains {
            None => ranked_sets.clone(),
            Some(want) => ranked_sets
                .iter()
                .filter(|(_, s)| s.items.iter().any(|i| i.item_id == want))
                .cloned()
                .collect(),
        };
        let mut all_set_item_ids: Vec<ItemId> = Vec::new();
        {
            let mut seen = HashSet::new();
            for s in &sets_for_size {
                for st in &s.items {
                    if seen.insert(st.item_id) {
                        all_set_item_ids.push(st.item_id);
                    }
                }
            }
        }

        let sort_slot_list = |list: &[ItemSlotStat]| -> Vec<ItemSlotStat> {
            let mut v: Vec<ItemSlotStat> = list.to_vec();
            v.sort_by(|a, b| match sort_by {
                DraftSheetSort::Win => b
                    .win_rate
                    .total_cmp(&a.win_rate)
                    .then_with(|| b.games.cmp(&a.games)),
                DraftSheetSort::Pick => b
                    .pick_rate
                    .total_cmp(&a.pick_rate)
                    .then_with(|| b.games.cmp(&a.games)),
            });
            v
        };
        let early_items: Vec<ItemSlotStat> = sort_slot_list(
            &build
                .analytics
                .early_items
                .iter()
                .filter(|x| x.item_id.is_some())
                .cloned()
                .collect::<Vec<_>>(),
        );
        let focused_early_stat = self
            .draft_sheet_focused_early
            .and_then(|id| early_items.iter().find(|e| e.item_id == Some(id)).cloned());

        // ── Small UI helpers ──
        let tabs_small = |active: bool| -> gpui::Div {
            div()
                .h(px(24.0))
                .px(px(9.0))
                .rounded(px(6.0))
                .border_1()
                .flex()
                .items_center()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(11.0))
                .when(active, |el| {
                    el.bg(c(SURFACE_3))
                        .text_color(c(0xffffff))
                        .border_color(white_a(0.14))
                })
                .when(!active, |el| {
                    el.border_color(gpui::hsla(0.0, 0.0, 0.0, 0.0))
                        .text_color(c(TEXT_SECONDARY))
                        .hover(|s| s.text_color(c(0xffffff)).bg(white_a(0.06)))
                })
        };

        let heading = |title: AnyElement, tabs: AnyElement| -> AnyElement {
            div()
                .mb(px(10.0))
                .min_h(px(30.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(title)
                .child(tabs)
                .into_any_element()
        };

        let h3_style = |label: &str| {
            div()
                .font_family(FONT_DISPLAY)
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(if small { 16.0 } else { 18.0 }))
                .text_color(c(TEXT_PRIMARY))
                .child(label.to_string())
        };

        // ── 1. STICKY DOCK ──
        let dock_h = (root_h * 0.078).clamp(60.0, 78.0);
        let icon_size = (vp_w * 0.0215).clamp(25.0, 36.0);
        let route_icon = (vp_w * 0.0205).clamp(25.0, 34.0);

        let dock_sub = format!(
            "{} · {}",
            role.map(role_label).unwrap_or("Flex"),
            if build.win_rate > 0.0 {
                format!("{} WR", fmt_pct(build.win_rate))
            } else if self.draft_build_loading {
                "Loading…".into()
            } else {
                "Meta".into()
            }
        );
        let dock_active_section = self.draft_dock_section;
        let mut dock_spells = div().flex().items_center().gap(px(4.0));
        if let Some(pair) = active_spell_pair {
            for sid in pair {
                let sp = self.catalog.summoner_spells.get(&sid);
                if let Some(sp) = sp {
                    dock_spells = dock_spells.child(game_icon(
                        &self.image_cache,
                        &self.rt,
                        Some(&sp.icon_url),
                        &sp.name,
                        28.0,
                        7.0,
                        white_a(0.18),
                        true,
                        true,
                    ));
                }
            }
        }

        let dock_profile = champion_region_profile(
            champ_key.as_deref(),
            champ.as_ref().map(|c| c.tags.as_slice()).unwrap_or(&[]),
        );
        let dock_bayer = self
            .catalog
            .champion_splash_url(build.champion_id)
            .and_then(|url| {
                match self.image_cache.get_or_request_dithered_splash(
                    &url,
                    dock_profile.region,
                    dock_profile.cross,
                    champ_key.clone(),
                    &self.rt,
                ) {
                    ImageLookup::Ready(im) => Some(im),
                    _ => None,
                }
            });

        let dock = div()
            .relative()
            .h(px(dock_h))
            .flex_shrink_0()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap(px((vp_w * 0.01).clamp(8.0, 16.0)))
            .px(px(12.0))
            .bg(c(SURFACE_0))
            .border_b_1()
            .border_color(white_a(0.088))
            // `.df-dock-etch`: Bayer 4x4 dithered champion backdrop across the sticky dock
            .when_some(dock_bayer, |el, bayer_img| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .opacity(0.46)
                        .overflow_hidden()
                        .child(
                            img(bayer_img)
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover),
                        ),
                )
            })
            // `.df-dock::before`: 3px accented dot-matrix top accent rule
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(dither_rule_accent(accent, 0.35)),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(c_alpha(SURFACE_0, 0.72), 0.0),
                        linear_color_stop(c_alpha(SURFACE_0, 0.12), 0.55),
                    )),
            )
            .child(game_icon(
                &self.image_cache,
                &self.rt,
                champ.as_ref().map(|c| c.icon_url.as_str()),
                &champ_name,
                40.0,
                9.0,
                c(accent),
                true,
                true,
            ))
            .child(
                div()
                    .relative()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(if small { 17.0 } else { 21.0 }))
                            .text_color(c(TEXT_PRIMARY))
                            .child(champ_name.clone()),
                    )
                    .child(
                        div()
                            .mt(px(2.0))
                            .text_size(px(11.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child(dock_sub),
                    ),
            );

        let mut dock = dock;
        let jumps: [(&'static str, &'static str, u8); 3] = [
            ("diff/icon-layers.svg", "Builds", 1),
            ("diff/icon-box.svg", "Items", 2),
            ("diff/icon-arrow-up.svg", "Picks", 0),
        ];
        for (icon, label, sec) in jumps {
            let active = (dock_active_section == crate::models::DraftDockSection::Sheet && sec == 1)
                || (dock_active_section == crate::models::DraftDockSection::Matrix && sec == 2);
            dock = dock.child(
                div()
                    .id(SharedString::from(format!("ds-jump-{label}")))
                    .relative()
                    .h_full()
                    .px(px(if small { 4.0 } else { 8.0 }))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .text_size(px(if small { 12.5 } else { 13.0 }))
                    .whitespace_nowrap()
                    .when(active, |el| el.text_color(c(accent)))
                    .when(!active, |el| {
                        el.text_color(c(TEXT_SECONDARY))
                            .hover(|s| s.text_color(c(accent)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.draft_dock_section = match sec {
                            0 => crate::models::DraftDockSection::Top,
                            1 => crate::models::DraftDockSection::Sheet,
                            _ => crate::models::DraftDockSection::Matrix,
                        };
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(icon)
                            .size(px(14.0))
                            .text_color(if active { c(accent) } else { c(TEXT_SECONDARY) }),
                    )
                    .when(sec != 0, |el| el.child(label))
                    .when(active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .bottom(px(0.0))
                                .left(px(4.0))
                                .right(px(4.0))
                                .h(px(2.0))
                                .bg(c(accent)),
                        )
                    }),
            );
        }
        // External link → open full builds page
        let open_role = role;
        let open_mode = build.mode;
        let open_champ_id = build.champion_id;
        dock = dock
            .child(
                div()
                    .id("ds-open-full-build")
                    .h_full()
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_color(c(TEXT_SECONDARY))
                    .hover(|s| s.text_color(c(accent)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_champion(open_champ_id, open_role, Some(open_mode), cx);
                    }))
                    .child(
                        svg()
                            .path("diff/icon-external-link.svg")
                            .size(px(14.0))
                            .text_color(c(TEXT_SECONDARY)),
                    ),
            )
            .child(div().flex_1())
            .child(dock_spells);

        // Sync setup button
        {
            let setup_for_sync = active_rune_setup.clone();
            let synced = self.draft_sheet_synced;
            let syncing = self.draft_sheet_syncing;
            let cid = build.champion_id;
            dock = dock.child(
                div()
                    .id("ds-sync-setup")
                    .relative()
                    .overflow_hidden()
                    .rounded(px(8.0))
                    .py(px(9.0))
                    .px(px(15.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(7.0))
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(12.0))
                    .bg(c(0xf5f5f6))
                    .text_color(c(SURFACE_0))
                    .when(syncing || setup_for_sync.is_none(), |el| el.opacity(0.6))
                    .hover(|s| s.bg(c(0xe4e4e7)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.draft_sheet_syncing {
                            return;
                        }
                        let Some(setup) = setup_for_sync.clone() else {
                            return;
                        };
                        this.draft_sheet_syncing = true;
                        cx.notify();
                        let backend = this.backend.clone();
                        let rt = this.rt.clone();
                        let spells = active_spell_pair;
                        cx.spawn(async move |this, cx| {
                            let res = rt
                                .spawn(async move {
                                    backend.import_custom_setup(cid, setup, spells).await
                                })
                                .await
                                .unwrap_or_else(|e| Err(e.to_string()));
                            let _ = this.update(cx, |view, cx| {
                                view.draft_sheet_syncing = false;
                                match res {
                                    Ok(msg) => {
                                        view.draft_sheet_synced = true;
                                        view.show_toast(msg, cx);
                                    }
                                    Err(err) => view.show_toast(format!("Sync failed: {err}"), cx),
                                }
                                cx.notify();
                            });
                        })
                        .detach();
                    }))
                    .when(synced, |el| {
                        el.child(
                            svg()
                                .path("diff/icon-check.svg")
                                .size(px(14.0))
                                .text_color(c(0x16a34a)),
                        )
                        .child("Synced")
                    })
                    .when(!synced, |el| {
                        el.child(
                            svg()
                                .path("diff/icon-download.svg")
                                .size(px(14.0))
                                .text_color(c(SURFACE_0)),
                        )
                        .child(if syncing { "Syncing…" } else { "Sync setup" })
                    }),
            );
        }

        // ── 2. 3-COLUMN BUILD SHEET ──
        let col1_w = sheet_w * 0.34;
        let col2_w = sheet_w * 0.37;
        let col3_w = sheet_w * 0.29;

        // Col 1: Builds
        let sort_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(white_a(0.088))
            .bg(c(SURFACE_1))
            .child(
                tabs_small(sort_by == DraftSheetSort::Pick)
                    .id("ds-sort-pick")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_sort = DraftSheetSort::Pick;
                        cx.notify();
                    }))
                    .child("Pick rate"),
            )
            .child(
                tabs_small(sort_by == DraftSheetSort::Win)
                    .id("ds-sort-win")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_sort = DraftSheetSort::Win;
                        cx.notify();
                    }))
                    .child("Win rate"),
            );

        let b_row_head = div()
            .h(px(28.0))
            .px(px(if small { 6.0 } else { 9.0 }))
            .flex()
            .items_center()
            .gap(px(5.0))
            .font_family(FONT_SANS)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(10.0))
            .text_color(c(TEXT_SECONDARY))
            .border_b_1()
            .border_color(white_a(0.088))
            .child(div().flex_1().child("ITEM ORDER"))
            .child(div().w(px(col1_w * 0.18)).text_right().child("WR"))
            .child(div().w(px(col1_w * 0.18)).text_right().child("PICK"))
            .child(div().w(px(col1_w * 0.11)).text_right().child("G"));

        let mut builds_rows = div().flex().flex_col();
        for (idx, set) in short_variants.iter().enumerate() {
            let (orig_idx, set) = (set.0, &set.1);
            let is_selected = !has_custom_slots && orig_idx == safe_set_idx;
            let mut icons = div().flex().items_center().gap(px(5.0));
            for st in &set.items {
                icons = icons.child(self.ds_item_icon(st.item_id, icon_size, 6.0));
            }
            builds_rows = builds_rows.child(
                div()
                    .id(("ds-build-row", idx))
                    .relative()
                    .h(px((root_h * 0.066).clamp(48.0, 66.0)))
                    .px(px(if small { 6.0 } else { 9.0 }))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .border_b_1()
                    .border_color(white_a(0.088))
                    .cursor_pointer()
                    .when(is_selected, |el| {
                        el.overflow_hidden()
                            .bg(c_alpha(accent, 0.07))
                            .border_l_2()
                            .border_color(c(accent))
                            .child(
                                img(accent_dither_overlay_image(accent, false))
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .object_fit(gpui::ObjectFit::Cover),
                            )
                    })
                    .when(!is_selected, |el| el.hover(|s| s.bg(c(SURFACE_2))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.draft_sheet_selected_set = orig_idx;
                        this.draft_sheet_custom_slots = [None; 6];
                        this.draft_sheet_synced = false;
                        cx.notify();
                    }))
                    .child(div().flex_1().min_w(px(0.0)).child(icons))
                    .child(
                        div()
                            .w(px(col1_w * 0.18))
                            .text_right()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(if small { 10.5 } else { 11.5 }))
                            .text_color(draft_wr_class(Some(set.win_rate), Some(set.games)))
                            .child(fmt_pct(set.win_rate)),
                    )
                    .child(
                        div()
                            .w(px(col1_w * 0.18))
                            .text_right()
                            .flex()
                            .flex_col()
                            .items_end()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(if small { 10.5 } else { 11.5 }))
                            .text_color(c(0xe4e4e7))
                            .child(fmt_pct(set.pick_rate))
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .w_full()
                                    .h(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(white_a(0.12))
                                    .flex()
                                    .justify_end()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((set.pick_rate / 100.0).clamp(0.0, 1.0)))
                                            .bg(c(accent)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w(px(col1_w * 0.11))
                            .text_right()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(fmt_compact_draft(set.games)),
                    ),
            );
        }
        if short_variants.is_empty() {
            builds_rows = builds_rows.child(
                div()
                    .py(px(32.0))
                    .flex()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(c(TEXT_LOW))
                    .child(if self.draft_build_loading {
                        "Loading build variants…"
                    } else {
                        "No build variants available"
                    }),
            );
        }

        let col1 = div()
            .w(px(col1_w))
            .flex_shrink_0()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .child(heading(h3_style("Builds").into_any_element(), sort_tabs.into_any_element()))
            .child(b_row_head)
            .child(builds_rows)
            .child(
                div()
                    .id("ds-all-builds")
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .h(px(32.0))
                    .mt(px(8.0))
                    .px(px(9.0))
                    .cursor_pointer()
                    .text_size(px(12.0))
                    .text_color(c(accent))
                    .hover(|s| s.text_color(c(0xffffff)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.draft_sheet_explorer = DraftExplorerMode::Sets;
                        this.draft_dock_section = crate::models::DraftDockSection::Matrix;
                        cx.notify();
                    }))
                    .child(format!("All {} builds", sets_for_size.len()))
                    .child(
                        svg()
                            .path("diff/icon-arrow-up-right.svg")
                            .size(px(14.0))
                            .text_color(c(accent)),
                    ),
            );

        // Col 2: Runes + skill priority
        let rune_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(px(7.0))
            .border_1()
            .border_color(white_a(0.088))
            .bg(c(SURFACE_1))
            .child(
                tabs_small(self.draft_sheet_rune_tab == DraftRuneTab::Recommended)
                    .id("ds-rune-rec")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_rune_tab = DraftRuneTab::Recommended;
                        this.draft_sheet_rune_idx = 0;
                        this.draft_sheet_custom_perks = None;
                        cx.notify();
                    }))
                    .child("Ranked"),
            )
            .child(
                tabs_small(self.draft_sheet_rune_tab == DraftRuneTab::All)
                    .id("ds-rune-all")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_rune_tab = DraftRuneTab::All;
                        this.draft_sheet_rune_idx = 0;
                        this.draft_sheet_custom_perks = None;
                        cx.notify();
                    }))
                    .child("Presets"),
            );

        let rune_page_offset = (safe_rune_idx / 3) * 3;
        let rune_page_total = ((displayed_rune_options.len() + 2) / 3).max(1);

        let mut rune_cards = div().grid().grid_cols(3).gap(px(6.0));
        for (local_idx, opt) in displayed_rune_options
            .iter()
            .skip(rune_page_offset)
            .take(3)
            .enumerate()
        {
            let idx = rune_page_offset + local_idx;
            let keystone_id = opt.setup.selected_perk_ids.first().copied();
            let keystone = keystone_id.and_then(|id| self.catalog.runes.get(&id));
            let peer_idx = if idx == 0 { 1 } else { 0 };
            let peer_perks: Vec<RuneId> = displayed_rune_options
                .get(peer_idx)
                .map(|p| p.setup.selected_perk_ids.clone())
                .unwrap_or_default();
            let diff_perk = opt
                .setup
                .selected_perk_ids
                .iter()
                .enumerate()
                .skip(1)
                .take(5)
                .find(|(_, id)| !peer_perks.contains(id))
                .map(|(_, id)| *id);
            let side_id = diff_perk
                .or_else(|| opt.setup.selected_perk_ids.get(4).copied())
                .or_else(|| opt.setup.selected_perk_ids.get(1).copied());
            let side_rune = side_id.and_then(|id| self.catalog.runes.get(&id));
            let side_icon_url = side_rune
                .map(|r| r.icon_url.clone())
                .unwrap_or_else(|| cdrag_style_icon(opt.setup.sub_style_id));
            let _side_name = side_rune
                .map(|r| r.name.clone())
                .unwrap_or_else(|| style_name(opt.setup.sub_style_id).to_string());
            let is_selected = idx == safe_rune_idx;
            let opt_idx = idx;
            rune_cards = rune_cards.child(
                div()
                    .id(("ds-rune-card", idx))
                    .relative()
                    .rounded(px(8.0))
                    .border_1()
                    .when(is_selected, |el| {
                        el.border_color(c_alpha(accent, 0.55)).bg(c_alpha(accent, 0.12))
                    })
                    .when(!is_selected, |el| {
                        el.border_color(white_a(0.088))
                            .bg(c(SURFACE_1))
                            .hover(|s| s.bg(c(SURFACE_2)).border_color(white_a(0.20)))
                    })
                    .p(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .when(!small, |el| {
                        el.flex_row().gap(px(8.0)).px(px(8.0)).py(px(9.0))
                    })
                    .when(small, |el| el.flex_col().items_center())
                    .cursor_pointer()
                    .font_family(FONT_MONO)
                    .text_center()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.draft_sheet_rune_idx = opt_idx;
                        this.draft_sheet_custom_perks = None;
                        this.draft_sheet_synced = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .when_some(keystone.map(|k| k.icon_url.clone()), |el, url| {
                                el.child(
                                    match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
                                        ImageLookup::Ready(ri) => img(ri)
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded_full()
                                            .object_fit(gpui::ObjectFit::Cover)
                                            .into_any_element(),
                                        _ => div()
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded_full()
                                            .bg(c(SURFACE_0))
                                            .into_any_element(),
                                    },
                                )
                            })
                            .child(match self.image_cache.get_or_request_uncropped(&side_icon_url, &self.rt) {
                                ImageLookup::Ready(ri) => img(ri)
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded_full()
                                    .object_fit(gpui::ObjectFit::Cover)
                                    .border_1()
                                    .border_color(white_a(0.14))
                                    .into_any_element(),
                                _ => div()
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded_full()
                                    .bg(c(SURFACE_0))
                                    .into_any_element(),
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(11.5))
                                    .text_color(draft_wr_class(opt.win_rate, Some(opt.games)))
                                    .child(opt.win_rate.map(fmt_pct).unwrap_or_else(|| "—".into())),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(if opt.games > 0 {
                                        format!("{} G", fmt_compact_draft(opt.games))
                                    } else {
                                        "Preset".into()
                                    }),
                            ),
                    ),
            );
        }

        let caption_text = if self.draft_sheet_custom_perks.is_some() {
            "Custom page · Click Sync to apply".to_string()
        } else if let Some(opt) = &active_rune_option {
            format!("{} · {} games", opt.label, fmt_compact_draft(opt.games))
        } else {
            "Meta runes".into()
        };
        let mut rune_caption = div()
            .mt(px(6.0))
            .min_h(px(20.0))
            .flex()
            .items_center()
            .text_size(px(10.5))
            .text_color(c(TEXT_SECONDARY))
            .child(caption_text);
        if self.draft_sheet_custom_perks.is_some() {
            rune_caption = rune_caption.child(
                div()
                    .id("ds-rune-reset")
                    .ml(px(8.0))
                    .cursor_pointer()
                    .text_color(c(accent))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_custom_perks = None;
                        cx.notify();
                    }))
                    .child("Reset"),
            );
        }
        if rune_page_total > 1 {
            rune_caption = rune_caption
                .child(div().flex_1())
                .child(
                    div()
                        .id("ds-rune-prev")
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(c(SURFACE_3)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let total = ((this
                                .draft_build
                                .as_ref()
                                .map(|b| build_draft_rune_options(b, &this.catalog).len())
                                .unwrap_or(1)
                                + 2)
                                / 3)
                                .max(1);
                            let cur = this.draft_sheet_rune_idx / 3;
                            let prev = (cur + total - 1) % total;
                            this.draft_sheet_rune_idx = prev * 3;
                            this.draft_sheet_custom_perks = None;
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-chevron-left.svg")
                                .size(px(14.0))
                                .text_color(c(TEXT_SECONDARY)),
                        ),
                )
                .child(
                    div()
                        .mx(px(4.0))
                        .font_family(FONT_MONO)
                        .text_size(px(10.0))
                        .child(format!("{} / {}", safe_rune_idx / 3 + 1, rune_page_total)),
                )
                .child(
                    div()
                        .id("ds-rune-next")
                        .w(px(20.0))
                        .h(px(20.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.bg(c(SURFACE_3)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let total = ((this
                                .draft_build
                                .as_ref()
                                .map(|b| build_draft_rune_options(b, &this.catalog).len())
                                .unwrap_or(1)
                                + 2)
                                / 3)
                                .max(1);
                            let cur = this.draft_sheet_rune_idx / 3;
                            let next = (cur + 1) % total;
                            this.draft_sheet_rune_idx = next * 3;
                            this.draft_sheet_custom_perks = None;
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("diff/icon-chevron-right.svg")
                                .size(px(14.0))
                                .text_color(c(TEXT_SECONDARY)),
                        ),
                );
        }

        let rune_size = (vp_w * 0.0195).clamp(24.0, 34.0);
        let keystone_size = (vp_w * 0.0225).clamp(27.0, 38.0);
        let rune_row_h = (root_h * 0.046).clamp(34.0, 46.0);

        let (_, primary_hex, _) = draft_style_meta(primary_style_id);
        let (p_name, _, _) = draft_style_meta(primary_style_id);
        let mut primary_col = div()
            .flex()
            .flex_col()
            .items_center()
            .min_w(px(0.0))
            .flex_1()
            .child(
                div()
                    .mb(px(5.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(11.5))
                    .text_color(c(primary_hex))
                    .child(style_name(primary_style_id)),
            );

        // Keystone row
        let ks_four = primary_keystones.len() >= 4;
        let mut ks_row = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if ks_four { 4.0 } else { 8.0 }))
            .h(px(rune_row_h));
        for r in primary_keystones.iter().take(if ks_four { 4 } else { 5 }) {
            let lit = primary_selected.contains(&r.id);
            let size = if ks_four { keystone_size * 0.9 } else { keystone_size };
            ks_row = ks_row.child(
                div()
                    .id(SharedString::from(format!("ds-ks-{}", r.id.0)))
                    .cursor_pointer()
                    .on_click(make_customize_listener(0, false, r.id, cx))
                    .child(self.ds_rune_img(r, size, lit, primary_hex)),
            );
        }
        primary_col = primary_col.child(ks_row);
        for (t_idx, tier) in primary_tiers.iter().take(3).enumerate() {
            let mut row = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px((vp_w * 0.006).clamp(5.0, 11.0)))
                .h(px(rune_row_h));
            for r in tier {
                let lit = primary_selected.contains(&r.id);
                row = row.child(
                    div()
                        .id(SharedString::from(format!("ds-pr-{}-{}", t_idx, r.id.0)))
                        .cursor_pointer()
                        .on_click(make_customize_listener(t_idx + 1, false, r.id, cx))
                        .child(self.ds_rune_img(r, rune_size, lit, primary_hex)),
                );
            }
            primary_col = primary_col.child(row);
        }

        let (_, sub_hex, _) = draft_style_meta(sub_style_id);
        let mut sub_col = div()
            .flex()
            .flex_col()
            .items_center()
            .min_w(px(0.0))
            .flex_1()
            .child(
                div()
                    .mb(px(5.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(11.5))
                    .text_color(c(sub_hex))
                    .child(style_name(sub_style_id)),
            );
        for (t_idx, tier) in sub_tiers.iter().take(3).enumerate() {
            let mut row = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px((vp_w * 0.006).clamp(5.0, 11.0)))
                .h(px(rune_row_h));
            for r in tier {
                let lit = sub_selected.contains(&r.id);
                row = row.child(
                    div()
                        .id(SharedString::from(format!("ds-sr-{}-{}", t_idx, r.id.0)))
                        .cursor_pointer()
                        .on_click(make_customize_listener(t_idx, true, r.id, cx))
                        .child(self.ds_rune_img(r, rune_size, lit, sub_hex)),
                );
            }
            sub_col = sub_col.child(row);
        }
        if !shard_perks.is_empty() {
            let mut shard_row = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(9.0))
                .h(px(rune_row_h));
            for sid in &shard_perks {
                let info = self.catalog.runes.get(sid);
                let size = (vp_w * 0.0155).clamp(20.0, 25.0);
                let el: AnyElement = match info
                    .map(|r| r.icon_url.as_str())
                    .filter(|u| !u.is_empty())
                    .and_then(|u| match self.image_cache.get_or_request_uncropped(u, &self.rt) {
                        ImageLookup::Ready(ri) => Some(ri),
                        _ => None,
                    }) {
                    Some(ri) => img(ri)
                        .w(px(size))
                        .h(px(size))
                        .rounded_full()
                        .border_1()
                        .border_color(c_alpha(ACCENT_GOLD, 0.55))
                        .bg(c(SURFACE_0))
                        .object_fit(gpui::ObjectFit::Contain)
                        .into_any_element(),
                    None => div()
                        .w(px(size))
                        .h(px(size))
                        .rounded_full()
                        .border_1()
                        .border_color(c_alpha(ACCENT_GOLD, 0.55))
                        .bg(c(SURFACE_0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(8.0))
                        .text_color(c(0xf6d78a))
                        .child("SH")
                        .into_any_element(),
                };
                shard_row = shard_row.child(el);
            }
            sub_col = sub_col.child(shard_row);
        }

        let rune_paths = div()
            .my(px(10.0))
            .grid()
            .grid_cols(2)
            .gap(px(10.0))
            .items_start()
            .child(primary_col)
            .child(sub_col);

        let mut skill_bar = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .pt(px(9.0))
            .mt(px(4.0))
            .border_t_1()
            .border_color(white_a(0.14))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(c(ACCENT_GOLD))
                    .child("Skill priority"),
            )
            .child(div().flex_1());
        for (idx, sk) in skill_priority.iter().enumerate() {
            if idx > 0 {
                skill_bar = skill_bar.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c(0x71717a))
                        .child("›"),
                );
            }
            let letter = match sk {
                SkillKey::Q => "Q",
                SkillKey::W => "W",
                SkillKey::E => "E",
                SkillKey::R => "R",
            };
            skill_bar = skill_bar.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(self.ds_skill_icon(champ_key.as_deref(), &build.patch, *sk, 21.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(12.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child(letter),
                    ),
            );
        }

        let col2 = div()
            .w(px(col2_w))
            .flex_shrink_0()
            .min_w(px(0.0))
            .pl(px(gap))
            .flex()
            .flex_col()
            .child(heading(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.0))
                    .child(h3_style("Runes"))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(TEXT_SECONDARY))
                            .child("WR"),
                    )
                    .into_any_element(),
                rune_tabs.into_any_element(),
            ))
            .child(rune_cards)
            .child(rune_caption)
            .child(rune_paths)
            .child(skill_bar);

        // Col 3: Spells + selected item path
        let mut spell_rows = div().flex().flex_col();
        for (idx, sp) in spell_options.iter().enumerate() {
            let is_selected = idx == safe_spell_idx;
            let non_flash = sp
                .spells
                .iter()
                .copied()
                .find(|id| id.0 != 4)
                .unwrap_or(sp.spells[1]);
            let label = self
                .catalog
                .summoner_spells
                .get(&non_flash)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "Spells".into());
            let mut icons = div().flex().items_center().gap(px(3.0));
            for sid in sp.spells {
                if let Some(info) = self.catalog.summoner_spells.get(&sid) {
                    if !info.icon_url.is_empty() {
                        icons = icons.child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            Some(&info.icon_url),
                            &info.name,
                            24.0,
                            5.0,
                            white_a(0.17),
                            true,
                            true,
                        ));
                    }
                }
            }
            spell_rows = spell_rows.child(
                div()
                    .id(("ds-spell-row", idx))
                    .relative()
                    .h(px((root_h * 0.044).clamp(34.0, 42.0)))
                    .px(px(if small { 4.0 } else { 8.0 }))
                    .flex()
                    .items_center()
                    .gap(px(if small { 4.0 } else { 9.0 }))
                    .border_b_1()
                    .border_color(white_a(0.088))
                    .cursor_pointer()
                    .when(is_selected, |el| {
                        el.bg(linear_gradient(
                            90.0,
                            linear_color_stop(c_alpha(accent, 0.12), 0.0),
                            linear_color_stop(c_alpha(accent, 0.0), 0.85),
                        ))
                        .border_l_1()
                        .border_color(c(accent))
                    })
                    .when(!is_selected, |el| el.hover(|s| s.bg(c(SURFACE_2))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.draft_sheet_spell_idx = idx;
                        this.draft_sheet_synced = false;
                        cx.notify();
                    }))
                    .child(icons)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(if small { 11.0 } else { 12.0 }))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .when(is_selected, |el| el.text_color(c(accent)))
                            .when(!is_selected, |el| el.text_color(c(TEXT_PRIMARY)))
                            .child(label),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(if small { 10.5 } else { 11.5 }))
                            .text_color(draft_wr_class(Some(sp.win_rate), None))
                            .child(fmt_pct(sp.win_rate)),
                    )
                    .child(
                        div()
                            .w(px(if small { 30.0 } else { 42.0 }))
                            .text_right()
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child(format!("{}G", fmt_compact_draft(sp.games))),
                    ),
            );
        }

        let mut route_rows = div().flex().flex_col();
        let route_label = |s: &str| {
            div()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(10.5))
                .text_color(c(TEXT_SECONDARY))
                .child(s.to_string())
        };
        // Start row
        route_rows = route_rows.child(
            div()
                .mt(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(route_label("Start"))
                .child(
                    div().flex().items_center().gap(px(5.0)).children(
                        active_start_ids
                            .iter()
                            .take(3)
                            .map(|&id| self.ds_item_icon(id, route_icon, 7.0)),
                    ),
                ),
        );
        // Core / Custom row
        let core_label = if has_custom_slots { "Custom" } else { "Core" };
        let path_inline_arrow = active_path_ids.len() < 5;
        route_rows = route_rows.child(
            div()
                .mt(px(12.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(route_label(core_label))
                .child(
                    div().flex().items_center().gap(px(4.0)).children(
                        active_path_ids.iter().enumerate().flat_map(|(idx, &id)| {
                            let mut v: Vec<AnyElement> = Vec::new();
                            if idx > 0 && path_inline_arrow {
                                v.push(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c(0x71717a))
                                        .child("›")
                                        .into_any_element(),
                                );
                            }
                            v.push(self.ds_item_icon(id, route_icon, 7.0));
                            v
                        }),
                    ),
                ),
        );
        if !situational_ids.is_empty() {
            route_rows = route_rows.child(
                div()
                    .mt(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(route_label("Situational"))
                    .child(
                        div().flex().items_center().gap(px(5.0)).children(
                            situational_ids
                                .iter()
                                .map(|&id| self.ds_item_icon(id, route_icon, 7.0)),
                        ),
                    ),
            );
        }

        let col3 = div()
            .w(px(col3_w))
            .flex_shrink_0()
            .min_w(px(0.0))
            .pl(px(gap))
            .flex()
            .flex_col()
            .child(heading(
                h3_style("Spells").into_any_element(),
                div()
                    .text_size(px(11.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child("WR · Games")
                    .into_any_element(),
            ))
            .child(spell_rows)
            .child(
                div()
                    .mt(px(18.0))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .mb(px(4.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(h3_style("Item path"))
                            .child(
                                div()
                                    .id("ds-edit-path")
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .text_color(c(accent))
                                    .hover(|s| s.text_color(c(0xffffff)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.draft_sheet_explorer = DraftExplorerMode::Slots;
                                        this.draft_dock_section = crate::models::DraftDockSection::Matrix;
                                        cx.notify();
                                    }))
                                    .child("Edit ↓"),
                            ),
                    )
                    .child(route_rows),
            );

        let sheet = div()
            .flex()
            .items_stretch()
            .py(px((root_h * 0.022).clamp(14.0, 24.0)))
            .w_full()
            .child(col1)
            .child(col2)
            .child(col3);

        // ── 3. ITEM EXPLORER ──
        let explorer_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(white_a(0.088))
            .bg(c(SURFACE_1))
            .children([
                (DraftExplorerMode::Slots, "By slot"),
                (DraftExplorerMode::Sets, "Core sets"),
                (DraftExplorerMode::Early, "Early game"),
            ]
            .into_iter()
            .map(|(m, label)| {
                let active = self.draft_sheet_explorer == m;
                div()
                    .id(SharedString::from(format!("ds-explore-{label}")))
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .when(active, |el| {
                        el.bg(c(SURFACE_3))
                            .text_color(c(accent))
                            .border_1()
                            .border_color(white_a(0.10))
                    })
                    .when(!active, |el| {
                        el.text_color(c(TEXT_SECONDARY))
                            .hover(|s| s.text_color(c(0xffffff)).bg(white_a(0.065)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if m != DraftExplorerMode::Sets {
                            this.draft_sheet_contains = None;
                        }
                        this.draft_sheet_explorer = m;
                        cx.notify();
                    }))
                    .child(label)
            }));

        let explore_sort_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(white_a(0.088))
            .bg(c(SURFACE_1))
            .child(
                tabs_small(sort_by == DraftSheetSort::Pick)
                    .id("ds-explore-pick")
                    .cursor_pointer()
                    .px(px(12.0))
                    .py(px(6.0))
                    .text_size(px(12.0))
                    .font_family(FONT_SANS)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_sort = DraftSheetSort::Pick;
                        cx.notify();
                    }))
                    .child("Pick rate"),
            )
            .child(
                tabs_small(sort_by == DraftSheetSort::Win)
                    .id("ds-explore-win")
                    .cursor_pointer()
                    .px(px(12.0))
                    .py(px(6.0))
                    .text_size(px(12.0))
                    .font_family(FONT_SANS)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.draft_sheet_sort = DraftSheetSort::Win;
                        cx.notify();
                    }))
                    .child("Win rate"),
            );

        let explore_head = div()
            .mb(px(14.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(21.0))
                    .text_color(c(TEXT_PRIMARY))
                    .child("Item explorer"),
            )
            .child(explorer_tabs)
            .child(div().flex_1())
            .child(explore_sort_tabs);

        let label_caps = |s: &str| {
            div()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::BOLD)
                .text_size(px(10.5))
                .text_color(c(TEXT_SECONDARY))
                .child(s.to_string())
        };

        let explorer_body: AnyElement = match self.draft_sheet_explorer {
            DraftExplorerMode::Slots => {
                let mut tools = div()
                    .mb(px(14.0))
                    .min_h(px(36.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .child(label_caps("Your path"))
                    .child(
                        div().flex().items_center().gap(px(4.0)).children(
                            (0..6).map(|slot_idx| {
                                let cur = active_slots[slot_idx];
                                let placeholder = if slot_idx == 1 {
                                    "B".to_string()
                                } else if slot_idx == 0 {
                                    "1".to_string()
                                } else {
                                    slot_idx.to_string()
                                };
                                let el: AnyElement = match cur {
                                    Some(id) => self.ds_item_icon(id, 29.0, 7.0),
                                    None => div()
                                        .w(px(29.0))
                                        .h(px(29.0))
                                        .rounded(px(7.0))
                                        .border_1()
                                        .border_color(white_a(0.22))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(12.0))
                                        .text_color(c(0x71717a))
                                        .child(placeholder)
                                        .into_any_element(),
                                };
                                el
                            }),
                        ),
                    );
                if has_custom_slots {
                    tools = tools.child(
                        div()
                            .id("ds-path-reset")
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .px(px(13.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.088))
                            .bg(white_a(0.055))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(0xe4e4e7))
                            .hover(|s| s.bg(c(0x242631)).border_color(white_a(0.20)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.draft_sheet_custom_slots = [None; 6];
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-rotate.svg")
                                    .size(px(12.0))
                                    .text_color(c(0xe4e4e7)),
                            )
                            .child("Reset"),
                    );
                }
                if let Some(recent) = recent_custom_item {
                    tools = tools.child(
                        div()
                            .id("ds-matching-sets")
                            .flex()
                            .items_center()
                            .px(px(13.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.088))
                            .bg(white_a(0.055))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(accent))
                            .when(matching_sets_count == 0, |el| el.opacity(0.42))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_sheet_contains = Some(recent);
                                this.draft_sheet_explorer = DraftExplorerMode::Sets;
                                cx.notify();
                            }))
                            .child(format!("{matching_sets_count} matching sets →")),
                    );
                }
                tools = tools.child(div().flex_1()).child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c(TEXT_SECONDARY))
                        .child("WR · Pick rate · Avg. buy time"),
                );

                let tile_icon = if vp_w <= 1440.0 { 31.0 } else { 36.0 };
                let col_gap = if vp_w <= 1440.0 { 6.0 } else { 10.0 };
                let mut cols = div().grid().grid_cols(6).gap(px(col_gap));
                for slot_idx in 0..6 {
                    let items: Vec<ItemSlotStat> = sort_slot_list(&draft_slot_items(build, slot_idx))
                        .into_iter()
                        .take(6)
                        .collect();
                    let mut col = div()
                        .flex()
                        .flex_col()
                        .min_w(px(0.0))
                        .child(
                            div()
                                .mb(px(9.0))
                                .py(px(7.0))
                                .border_b_1()
                                .border_color(white_a(0.088))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .font_family(FONT_DISPLAY)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(if vp_w <= 1440.0 { 13.0 } else { 14.5 }))
                                .text_color(c(0xe4e4e7))
                                .child(DRAFT_SLOT_LABELS[slot_idx])
                                .child(
                                    div()
                                        .ml_auto()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_size(px(11.0))
                                        .text_color(c(TEXT_SECONDARY))
                                        .child(items.len().to_string()),
                                ),
                        );
                    if items.is_empty() {
                        col = col.child(
                            div()
                                .h(px(40.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(white_a(0.16))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child("—"),
                        );
                    }
                    for st in items {
                        let Some(id) = st.item_id else { continue };
                        let info = self.catalog.items.get(&id);
                        let chosen = active_slots[slot_idx] == Some(id);
                        let item_name = info
                            .map(|i| i.name.clone())
                            .unwrap_or_else(|| format!("#{}", id.0));
                        col = col.child(
                            div()
                                .id(SharedString::from(format!("ds-tile-{}-{}", slot_idx, id.0)))
                                .relative()
                                .mb(px(7.0))
                                .w_full()
                                .p(px(if vp_w <= 1440.0 { 8.0 } else { 10.0 }))
                                .rounded(px(10.0))
                                .border_1()
                                .when(chosen, |el| {
                                    el.border_color(c_alpha(accent, 0.55)).bg(linear_gradient(
                                        115.0,
                                        linear_color_stop(c_alpha(accent, 0.12), 0.0),
                                        linear_color_stop(c(SURFACE_1), 1.0),
                                    ))
                                })
                                .when(!chosen, |el| {
                                    el.border_color(white_a(0.05))
                                        .bg(c(SURFACE_1))
                                        .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.16)))
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.draft_sheet_synced = false;
                                    let active_ids = this.draft_sheet_active_slots();
                                    for s in 0..6 {
                                        if s != slot_idx && active_ids[s] == Some(id) {
                                            this.draft_sheet_custom_slots[s] = Some(None);
                                        }
                                    }
                                    if active_ids[slot_idx] == Some(id) {
                                        this.draft_sheet_custom_slots[slot_idx] = Some(None);
                                    } else {
                                        this.draft_sheet_custom_slots[slot_idx] = Some(Some(id));
                                    }
                                    cx.notify();
                                }))
                                .when(chosen, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .top(px(7.0))
                                            .right(px(8.0))
                                            .text_size(px(11.0))
                                            .text_color(c(accent))
                                            .child("✓"),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(self.ds_item_icon(id, tile_icon, 8.0))
                                        .child(
                                            div()
                                                .min_w(px(0.0))
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .font_family(FONT_MONO)
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_size(px(11.5))
                                                        .text_color(draft_wr_class(
                                                            Some(st.win_rate),
                                                            Some(st.games),
                                                        ))
                                                        .child(fmt_pct(st.win_rate)),
                                                )
                                                .child(
                                                    div()
                                                        .font_family(FONT_MONO)
                                                        .text_size(px(10.0))
                                                        .text_color(c(TEXT_SECONDARY))
                                                        .child(format!(
                                                            "{} {}",
                                                            fmt_compact_draft(st.games),
                                                            if st.games == 1 { "game" } else { "games" }
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(7.0))
                                        .truncate()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(if vp_w <= 1440.0 { 10.5 } else { 11.5 }))
                                        .when(chosen, |el| el.text_color(c(accent)))
                                        .when(!chosen, |el| el.text_color(c(0xe4e4e7)))
                                        .child(item_name),
                                )
                                .child(
                                    div()
                                        .mt(px(4.0))
                                        .h(px(2.0))
                                        .rounded(px(999.0))
                                        .bg(white_a(0.12))
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative((st.pick_rate / 100.0).clamp(0.0, 1.0)))
                                                .bg(c(accent)),
                                        ),
                                )
                                .child(
                                    div()
                                        .mt(px(6.0))
                                        .flex()
                                        .items_center()
                                        .font_family(FONT_MONO)
                                        .text_size(px(10.0))
                                        .text_color(c(TEXT_SECONDARY))
                                        .child(format!("{} PR", fmt_pct(st.pick_rate)))
                                        .when_some(st.avg_time_min, |el, t| {
                                            el.child(
                                                div()
                                                    .ml_auto()
                                                    .child(format!("{t}m")),
                                            )
                                        }),
                                ),
                        );
                    }
                    cols = cols.child(col);
                }
                div()
                    .flex()
                    .flex_col()
                    .child(tools)
                    .child(cols)
                    .child(
                        div()
                            .mt(px(12.0))
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(
                                "Each column shows independent purchases. Selecting an item updates your active path for reference.",
                            ),
                    )
                    .into_any_element()
            }
            DraftExplorerMode::Sets => {
                let mut tools = div()
                    .mb(px(14.0))
                    .min_h(px(36.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0));
                if available_sizes.len() > 1 {
                    tools = tools.child(label_caps("Items")).child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .p(px(3.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.088))
                            .bg(c(SURFACE_1))
                            .children(available_sizes.iter().map(|&len| {
                                let active = set_size == len;
                                div()
                                    .id(SharedString::from(format!("ds-setsize-{len}")))
                                    .w(px(30.0))
                                    .h(px(26.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.0))
                                    .when(active, |el| {
                                        el.bg(c(SURFACE_3))
                                            .text_color(c(accent))
                                            .border_1()
                                            .border_color(white_a(0.10))
                                    })
                                    .when(!active, |el| {
                                        el.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.text_color(c(0xffffff)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.draft_sheet_set_size = len;
                                        this.draft_sheet_contains = None;
                                        this.draft_sheet_selected_set = 0;
                                        this.draft_sheet_custom_slots = [None; 6];
                                        cx.notify();
                                    }))
                                    .child(len.to_string())
                            })),
                    );
                }
                let contains_label = match self.draft_sheet_contains {
                    None => "All items".to_string(),
                    Some(id) => self
                        .catalog
                        .items
                        .get(&id)
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.0)),
                };
                tools = tools
                    .child(label_caps("Contains"))
                    .child(
                        div()
                            .id("ds-contains-cycle")
                            .h(px(33.0))
                            .px(px(11.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.088))
                            .bg(c(SURFACE_2))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.0))
                            .text_color(c(0xe4e4e7))
                            .hover(|s| s.bg(c(SURFACE_3)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let mut list: Vec<Option<ItemId>> = vec![None];
                                list.extend(cx_items(this));
                                let cur = list
                                    .iter()
                                    .position(|x| *x == this.draft_sheet_contains)
                                    .unwrap_or(0);
                                this.draft_sheet_contains =
                                    list[(cur + 1) % list.len()];
                                cx.notify();
                            }))
                            .child(contains_label)
                            .child(
                                svg()
                                    .path("diff/icon-chevron-down.svg")
                                    .size(px(14.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            ),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(format!(
                                "{} sets · {} games",
                                filtered_core_sets.len(),
                                fmt_compact_draft(build.analytics.total_games)
                            )),
                    )
                    .child(
                        div()
                            .id("ds-view-setup")
                            .flex()
                            .items_center()
                            .px(px(13.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.088))
                            .bg(white_a(0.055))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(0xe4e4e7))
                            .hover(|s| s.bg(c(0x242631)).border_color(white_a(0.20)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.draft_dock_section = crate::models::DraftDockSection::Sheet;
                                cx.notify();
                            }))
                            .child("View setup ↑"),
                    );

                let set_cols = (((sheet_w - 24.0) / 192.0).floor() as usize).clamp(2, 6) as u16;
                let mut grid = div().grid().grid_cols(set_cols).gap(px(10.0));
                for (visual_idx, (orig_idx, set)) in filtered_core_sets.iter().enumerate() {
                    let orig = *orig_idx;
                    let is_selected = !has_custom_slots && orig == safe_set_idx;
                    let label = if is_selected {
                        "Selected".to_string()
                    } else if visual_idx == 0 {
                        "Most played".to_string()
                    } else {
                        format!("Set {}", visual_idx + 1)
                    };
                    let mut icons = div().flex().items_center().gap(px(6.0));
                    for (i_idx, st) in set.items.iter().enumerate() {
                        if i_idx > 0 {
                            icons = icons.child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c(0x71717a))
                                    .child("›"),
                            );
                        }
                        icons = icons.child(self.ds_item_icon(st.item_id, 36.0, 8.0));
                    }
                    grid = grid.child(
                        div()
                            .id(("ds-set-card", visual_idx))
                            .relative()
                            .min_w(px(0.0))
                            .px(px(14.0))
                            .py(px(13.0))
                            .rounded(px(10.0))
                            .border_1()
                            .when(is_selected, |el| {
                                el.border_color(c_alpha(accent, 0.55)).bg(linear_gradient(
                                    115.0,
                                    linear_color_stop(c_alpha(accent, 0.12), 0.0),
                                    linear_color_stop(c(SURFACE_1), 1.0),
                                ))
                            })
                            .when(!is_selected, |el| {
                                el.border_color(white_a(0.05))
                                    .bg(c(SURFACE_1))
                                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.16)))
                            })
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_sheet_selected_set = orig;
                                this.draft_sheet_custom_slots = [None; 6];
                                this.draft_sheet_synced = false;
                                cx.notify();
                            }))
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
                                            .when(is_selected, |el| el.text_color(c(accent)))
                                            .when(!is_selected, |el| el.text_color(c(TEXT_SECONDARY)))
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(c(accent))
                                            .child(if is_selected { "✓" } else { "" }),
                                    ),
                            )
                            .child(div().my(px(10.0)).child(icons))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(12.0))
                                    .child(div().text_color(c(TEXT_SECONDARY)).child("Win rate"))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(draft_wr_class(
                                                Some(set.win_rate),
                                                Some(set.games),
                                            ))
                                            .child(fmt_pct(set.win_rate)),
                                    ),
                            )
                            .child(
                                div()
                                    .my(px(8.0))
                                    .h(px(2.0))
                                    .rounded(px(999.0))
                                    .bg(white_a(0.12))
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((set.pick_rate / 100.0).clamp(0.0, 1.0)))
                                            .bg(c(accent)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Pick rate")
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(0xe4e4e7))
                                            .child(fmt_pct(set.pick_rate)),
                                    ),
                            )
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Games")
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(0xe4e4e7))
                                            .child(fmt_compact_draft(set.games)),
                                    ),
                            ),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .child(tools)
                    .child(grid)
                    .child(
                        div()
                            .mt(px(12.0))
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child("Pick a set to replace your active item path above."),
                    )
                    .into_any_element()
            }
            DraftExplorerMode::Early => {
                let mut start_lane = div().flex().flex_wrap().items_center().gap(px(12.0));
                for (idx, st) in starting_sets.iter().enumerate() {
                    let chosen = idx == safe_start_idx;
                    let display_ids = start_display_ids(st);
                    let mut icons = div().flex().items_center().gap(px(4.0));
                    for id in display_ids {
                        icons = icons.child(self.ds_item_icon(id, 34.0, 7.0));
                    }
                    start_lane = start_lane.child(
                        div()
                            .id(("ds-start-card", idx))
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .px(px(15.0))
                            .py(px(11.0))
                            .rounded(px(10.0))
                            .border_1()
                            .when(chosen, |el| {
                                el.border_color(c_alpha(accent, 0.55)).bg(c_alpha(accent, 0.10))
                            })
                            .when(!chosen, |el| {
                                el.border_color(white_a(0.05))
                                    .bg(c(SURFACE_1))
                                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.16)))
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_sheet_start_idx = idx;
                                this.draft_sheet_synced = false;
                                cx.notify();
                            }))
                            .child(icons)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_start()
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_size(px(11.5))
                                            .text_color(draft_wr_class(
                                                Some(st.win_rate),
                                                Some(st.games),
                                            ))
                                            .child(format!("{} WR", fmt_pct(st.win_rate))),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.0))
                                            .font_family(FONT_MONO)
                                            .text_size(px(10.5))
                                            .text_color(c(TEXT_SECONDARY))
                                            .child(format!(
                                                "{} picked · {} games",
                                                fmt_pct(st.pick_rate),
                                                fmt_compact_draft(st.games)
                                            )),
                                    ),
                            ),
                    );
                }

                let early_cols = (((sheet_w - 24.0) / 158.0).floor() as usize).clamp(2, 8) as u16;
                let mut early_grid = div().grid().grid_cols(early_cols).gap(px(10.0));
                for st in early_items.iter().take(12) {
                    let Some(id) = st.item_id else { continue };
                    let info = self.catalog.items.get(&id);
                    let item_name = info
                        .map(|i| i.name.clone())
                        .unwrap_or_else(|| format!("#{}", id.0));
                    let focused = self.draft_sheet_focused_early == Some(id);
                    early_grid = early_grid.child(
                        div()
                            .id(SharedString::from(format!("ds-early-{}", id.0)))
                            .relative()
                            .p(px(10.0))
                            .rounded(px(10.0))
                            .border_1()
                            .when(focused, |el| {
                                el.border_color(c_alpha(accent, 0.55)).bg(c_alpha(accent, 0.10))
                            })
                            .when(!focused, |el| {
                                el.border_color(white_a(0.05))
                                    .bg(c(SURFACE_1))
                                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.16)))
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_sheet_focused_early = Some(id);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(self.ds_item_icon(id, 31.0, 8.0))
                                    .child(
                                        div()
                                            .min_w(px(0.0))
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(11.5))
                                                    .text_color(draft_wr_class(
                                                        Some(st.win_rate),
                                                        Some(st.games),
                                                    ))
                                                    .child(fmt_pct(st.win_rate)),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(10.0))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .child(format!(
                                                        "{} {}",
                                                        fmt_compact_draft(st.games),
                                                        if st.games == 1 { "game" } else { "games" }
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .mt(px(7.0))
                                    .truncate()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(10.5))
                                    .text_color(c(0xe4e4e7))
                                    .child(item_name),
                            )
                            .child(
                                div().mt(px(4.0)).h(px(2.0)).rounded(px(999.0)).bg(white_a(0.12)).child(
                                    div()
                                        .h_full()
                                        .w(relative((st.pick_rate / 100.0).clamp(0.0, 1.0)))
                                        .bg(c(accent)),
                                ),
                            )
                            .child(
                                div()
                                    .mt(px(6.0))
                                    .flex()
                                    .items_center()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(format!("{} PR", fmt_pct(st.pick_rate)))
                                    .when_some(st.avg_time_min, |el, t| {
                                        el.child(div().ml_auto().child(format!("{t}m")))
                                    }),
                            ),
                    );
                }
                let note: String = match &focused_early_stat {
                    Some(st) if st.item_id.is_some() => {
                        let id = st.item_id.unwrap();
                        let info = self.catalog.items.get(&id);
                        format!(
                            "{} · {}g{} · {} games",
                            info.map(|i| i.name.clone()).unwrap_or_else(|| format!("#{}", id.0)),
                            info.map(|i| i.gold).unwrap_or(0),
                            st.avg_time_min
                                .map(|t| format!(" · Average purchase at {t} min"))
                                .unwrap_or_default(),
                            fmt_compact_draft(st.games)
                        )
                    }
                    _ => "Click an early item for its average purchase time and gold cost.".into(),
                };
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .py(px(14.0))
                            .border_b_1()
                            .border_color(white_a(0.14))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mb(px(10.0))
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(16.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("Starting items"),
                            )
                            .child(start_lane),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .mb(px(10.0))
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(16.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("First 10 minutes"),
                            )
                            .child(early_grid)
                            .child(
                                div()
                                    .mt(px(12.0))
                                    .text_size(px(12.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(note),
                            ),
                    )
                    .into_any_element()
            }
        };

        let explorer = div()
            .pt(px(20.0))
            .pb(px(24.0))
            .flex()
            .flex_col()
            .child(explore_head)
            .child(explorer_body);

        // Dither rule (3px dotted hairline)
        let dither = div().h(px(3.0)).w_full().bg(white_a(0.06));

        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .child(dock)
            .child(sheet)
            .child(dither)
            .child(explorer)
            .into_any_element()
    }

    fn draft_sheet_active_setup(&self) -> Option<diff_types::RunePageSetup> {
        let build = self.draft_build.as_ref()?;
        let all = build_draft_rune_options(build, &self.catalog);
        let displayed: Vec<_> = if self.draft_sheet_rune_tab == DraftRuneTab::Recommended {
            let recs: Vec<_> = all.iter().filter(|r| r.recommended).cloned().collect();
            if recs.is_empty() { all.clone() } else { recs }
        } else {
            all.clone()
        };
        let idx = if self.draft_sheet_rune_idx < displayed.len() {
            self.draft_sheet_rune_idx
        } else {
            0
        };
        let opt = displayed.get(idx).cloned().or_else(|| all.first().cloned());
        match opt {
            Some(opt) => {
                let mut setup = opt.setup;
                if let Some(custom) = &self.draft_sheet_custom_perks {
                    setup.selected_perk_ids = custom.clone();
                }
                Some(setup)
            }
            None => Some(build.runes.clone()),
        }
    }

    fn draft_sheet_active_slots(&self) -> [Option<ItemId>; 6] {
        let Some(build) = self.draft_build.as_ref() else {
            return [None; 6];
        };
        let all_sets = ensure_core_sets(build);
        let set_size = if self.draft_sheet_set_size == 0 {
            3
        } else {
            self.draft_sheet_set_size
        };
        let exact: Vec<ItemSetStat> = all_sets
            .iter()
            .filter(|s| s.items.len() == set_size)
            .cloned()
            .collect();
        let sets = if exact.is_empty() { all_sets } else { exact };
        let idx = if self.draft_sheet_selected_set < sets.len() {
            self.draft_sheet_selected_set
        } else {
            0
        };
        let mut boot_candidates: Vec<ItemId> = build.items.boots.iter().copied().collect();
        boot_candidates.extend(build.analytics.boots.iter().filter_map(|b| b.item_id));
        let mut slots = match sets.get(idx) {
            Some(set) => {
                let ids: Vec<ItemId> = set.items.iter().map(|x| x.item_id).collect();
                map_set_to_slots(&ids, &boot_candidates)
            }
            None => {
                let mut ids: Vec<ItemId> = build.items.boots.iter().take(1).copied().collect();
                ids.extend(build.items.core.iter().copied());
                map_set_to_slots(&ids, &boot_candidates)
            }
        };
        for (i, custom) in self.draft_sheet_custom_slots.iter().enumerate() {
            if let Some(v) = custom {
                slots[i] = *v;
            }
        }
        slots
    }
}

fn cx_items(this: &DiffDesktopShell) -> Vec<Option<ItemId>> {
    // Collect all item ids from the active build's core sets (for the "Contains" cycler)
    let Some(build) = this.draft_build.as_ref() else {
        return Vec::new();
    };
    let all = ensure_core_sets(build);
    let size = if this.draft_sheet_set_size == 0 {
        3
    } else {
        this.draft_sheet_set_size
    };
    let exact: Vec<ItemSetStat> = all.iter().filter(|s| s.items.len() == size).cloned().collect();
    let sets = if exact.is_empty() { all } else { exact };
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for s in sets {
        for st in s.items {
            if seen.insert(st.item_id) {
                ids.push(Some(st.item_id));
            }
        }
    }
    ids
}

fn make_customize_listener(
    row_index: usize,
    is_secondary: bool,
    perk_id: RuneId,
    cx: &mut Context<DiffDesktopShell>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    cx.listener(move |this, _, _, cx| {
        let Some(setup) = this.draft_sheet_active_setup() else {
            return;
        };
        let mut next = this
            .draft_sheet_custom_perks
            .clone()
            .unwrap_or(setup.selected_perk_ids);
        while next.len() < 9 {
            next.push(RuneId(5008));
        }
        if !is_secondary {
            if row_index < next.len() {
                next[row_index] = perk_id;
            }
        } else if next[4] != perk_id && next[5] != perk_id {
            next[4] = next[5];
            next[5] = perk_id;
        }
        this.draft_sheet_custom_perks = Some(next);
        this.draft_sheet_synced = false;
        cx.notify();
    })
}

