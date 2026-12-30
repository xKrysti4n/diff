use super::*;

pub(crate) struct OverviewRenderCtx<'a> {
    pub build: &'a ChampionBuild,
    pub choices: &'a [BuildChoice],
    pub selected_idx: usize,
    pub champ_key: Option<&'a str>,
    pub compact: bool,
    pub wide: bool,
    pub comparing: bool,
}

const PATHS: [u32; 5] = [8000, 8100, 8200, 8300, 8400];

pub(super) fn column_width(viewport: f32, padding: f32, overview: bool) -> f32 {
    let width = if viewport >= 1400.0 {
        (viewport * 0.86).round()
    } else {
        viewport
    };
    if overview {
        width.min(1240.0 + padding * 2.0)
    } else {
        width
    }
}

fn keystone_size(count: usize, compact: bool, wide: bool, selected: bool) -> f32 {
    match (count >= 4 && !selected, compact, wide) {
        (true, true, _) => 33.0,
        (true, _, true) => 52.0,
        (true, _, _) => 46.0,
        (false, true, _) => 50.0,
        (false, _, true) => 78.0,
        _ => 64.0,
    }
}

impl DiffDesktopShell {
    fn bv_path_strip(&self, active: u32, excluded: Option<u32>, wide: bool) -> impl IntoElement {
        div()
            .h(px(24.0))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if wide { 10.0 } else { 7.0 }))
            .children(
                PATHS
                    .into_iter()
                    .filter(|id| Some(*id) != excluded)
                    .map(|id| {
                        let selected = active == id;
                        let label = style_meta(id).0;
                        div()
                            .id(SharedString::from(format!("bv-path-{excluded:?}-{id}")))
                            .opacity(if selected { 1.0 } else { 0.28 })
                            .tooltip(move |window, cx| {
                                Tooltip::element(move |_, _| {
                                    div()
                                        .bg(c(PATYNA_POPUP_BG))
                                        .rounded(px(4.0))
                                        .px(px(9.0))
                                        .py(px(5.0))
                                        .text_color(c(PATYNA_TEXT_PRIMARY))
                                        .child(label)
                                })
                                .build(window, cx)
                            })
                            .child(self.bv_style_icon(id, if selected { 22.0 } else { 17.0 }))
                    }),
            )
    }

    pub(crate) fn bv_render_overview(
        &self,
        ctx: OverviewRenderCtx<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let OverviewRenderCtx {
            build,
            choices,
            selected_idx,
            champ_key,
            compact,
            wide,
            comparing,
        } = ctx;

        let active_choice = choices.get(selected_idx);
        let empty_route = [None; 6];
        let active_custom_route = if comparing {
            &empty_route
        } else {
            &self.champ_custom_route
        };
        let has_custom_route = active_custom_route.iter().any(Option::is_some);

        let base_slots = default_six_slots(build, active_choice);
        let eff_slots = effective_six_slots(build, active_choice, active_custom_route);
        let base_route = item_route(build, active_choice);

        // ── LEFT COLUMN (26%): Builds + Spells ──
        let left_col =
            self.bv_render_overview_left(build, choices, selected_idx, wide, comparing, cx);

        // ── MIDDLE COLUMN (46%): Runes Forest + Skill Priority + Floating 1-18 Popup ──
        let mid_col =
            self.bv_render_overview_middle(build, champ_key, compact, wide, comparing, cx);

        // ── RIGHT COLUMN (28%): Items / Your Path with Gold Totals ──
        let right_col = self.bv_render_overview_right(
            &base_route,
            &base_slots,
            &eff_slots,
            has_custom_route,
            wide,
            comparing,
            cx,
        );

        div()
            .relative()
            .flex_1()
            .w_full()
            // Let the scroll region handle short windows without compressing the trees.
            .min_h(px(if wide { 472.0 } else { 418.0 }))
            .flex()
            .items_stretch()
            .child(div().w(relative(0.26)).min_w(px(230.0)).child(left_col))
            .child(div().w(relative(0.46)).min_w(px(360.0)).child(mid_col))
            .child(div().w(relative(0.28)).min_w(px(230.0)).child(right_col))
            .into_any_element()
    }

    fn bv_render_overview_left(
        &self,
        build: &ChampionBuild,
        choices: &[BuildChoice],
        selected_idx: usize,
        wide: bool,
        comparing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let keystone_id = build.runes.selected_perk_ids.first().copied();
        let keystone_info = keystone_id.and_then(|id| self.catalog.runes.get(&id));

        let builds_list = div()
            .flex()
            .flex_col()
            .children(choices.iter().enumerate().map(|(idx, choice)| {
                let active = idx == selected_idx;
                let preview_items: Vec<ItemId> = choice.items.iter().take(3).copied().collect();
                let preview_icons: Vec<Arc<RenderImage>> = preview_items
                    .iter()
                    .filter_map(|id| {
                        let url = self.catalog.items.get(id).map(|i| i.icon_url.as_str());
                        self.bv_lookup_icon(url, true)
                    })
                    .collect();
                let thumb_el: AnyElement = if let Some(first_item) = choice.items.first().copied() {
                    if idx == 0
                        && let Some(ks) = keystone_info
                        && let Some(im) = self.bv_lookup_icon(Some(ks.icon_url.as_str()), false)
                    {
                        img(im)
                            .w(px(34.0))
                            .h(px(34.0))
                            .object_fit(ObjectFit::Contain)
                            .into_any_element()
                    } else {
                        self.bv_item_icon(first_item, 32.0, 5.0, false)
                    }
                } else {
                    svg()
                        .path(choice.icon)
                        .size(px(22.0))
                        .text_color(if active {
                            c(PATYNA_ACCENT)
                        } else {
                            c(PATYNA_TEXT_SECONDARY)
                        })
                        .into_any_element()
                };

                let tip_title = choice.label;
                let tip_body = choice.subtitle;
                let tip_wr = fmt_pct(choice.win_rate);

                div()
                    .id(("bv-choice", idx))
                    .h(px(if wide { 70.0 } else { 62.0 }))
                    .px(px(18.0))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .cursor_pointer()
                    .when(active, |el| {
                        el.bg(linear_gradient(
                            90.0,
                            linear_color_stop(c(PATYNA_SELECTED_ROW), 0.0),
                            linear_color_stop(c_alpha(PATYNA_SELECTED_ROW, 0.0), 1.0),
                        ))
                    })
                    .when(!active, |el| el.hover(|s| s.bg(patyna_selected())))
                    .tooltip(move |window, cx| {
                        let imgs = preview_icons.clone();
                        let wr = tip_wr.clone();
                        Tooltip::element(move |_, _| {
                            div()
                                .w(px(268.0))
                                .rounded(px(8.0))
                                .bg(c(PATYNA_POPUP_BG))
                                .border_1()
                                .border_color(patyna_popup_border())
                                .p(px(12.0))
                                .shadow(vec![BoxShadow {
                                    color: black_a(0.62),
                                    offset: point(px(0.0), px(10.0)),
                                    blur_radius: px(28.0),
                                    spread_radius: px(0.0),
                                    inset: false,
                                }])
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
                                                .font_family(FONT_DISPLAY)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(14.0))
                                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                                .child(tip_title),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_MONO)
                                                .text_size(px(12.0))
                                                .text_color(c(PATYNA_ACCENT))
                                                .child(format!("{wr} WR")),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(PATYNA_TEXT_NUM))
                                        .child(tip_body),
                                )
                                .when(!imgs.is_empty(), |box_el| {
                                    box_el.child(
                                        div()
                                            .pt(px(7.0))
                                            .border_t_1()
                                            .border_color(patyna_border())
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .children(imgs.iter().cloned().map(|im| {
                                                img(im)
                                                    .w(px(28.0))
                                                    .h(px(28.0))
                                                    .rounded(px(4.0))
                                                    .object_fit(ObjectFit::Cover)
                                            })),
                                    )
                                })
                                .into_any_element()
                        })
                        .build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.champ_comparing_original {
                            return;
                        }
                        this.select_build_variant(idx, cx);
                    }))
                    .child(thumb_el)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(13.5))
                                    .text_color(if active {
                                        c(PATYNA_ACCENT)
                                    } else {
                                        c(PATYNA_TEXT_PRIMARY)
                                    })
                                    .child(choice.label),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.0))
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child(format!(
                                        "{} games",
                                        fmt_compact_games_count(choice.games)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(13.5))
                            .text_color(if active {
                                c(PATYNA_ACCENT)
                            } else {
                                patyna_wr_tone(choice.win_rate)
                            })
                            .child(fmt_pct(choice.win_rate)),
                    )
            }));

        // ── Spells section with D/F swap & Pick Rate ──
        let spell_options = spell_pair_options(build);
        let active_spell_idx = if comparing {
            0
        } else if self.champ_selected_spell_idx < spell_options.len() {
            self.champ_selected_spell_idx
        } else {
            0
        };
        let swap_df = self.champ_swap_spells_df;
        let rank_label = self.champ_min_rank.label();
        let active_choice_label = choices
            .get(selected_idx)
            .map(|c| c.label)
            .unwrap_or("Recommended");

        let swap_btn = div()
            .id("bv-swap-df-btn")
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(4.0))
            .font_family(FONT_MONO)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_size(px(11.0))
            .text_color(c(PATYNA_TEXT_SECONDARY))
            .hover(|s| s.text_color(c(PATYNA_ACCENT)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.champ_swap_spells_df = !this.champ_swap_spells_df;
                this.draft_sheet_synced = false;
                cx.notify();
            }))
            .child(
                svg()
                    .path("diff/icon-swap.svg")
                    .size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            )
            .child("D/F");

        let spells_list = div()
            .flex()
            .flex_col()
            .children(spell_options.iter().enumerate().map(|(idx, opt)| {
                let active = idx == active_spell_idx;
                let ordered = ordered_spell_pair(opt.spells, swap_df);
                let s0 = self.catalog.summoner_spells.get(&ordered[0]);
                let s1 = self.catalog.summoner_spells.get(&ordered[1]);
                let n0 = s0
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("Spell {}", ordered[0].0));
                let n1 = s1
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| format!("Spell {}", ordered[1].0));
                let pair_title = format!("{n0} + {n1}");
                let pick_str = format!("{:.1}% pick rate", opt.pick_rate);
                let non_flash = if opt.spells[0].0 == 4 {
                    opt.spells[1]
                } else {
                    opt.spells[0]
                };
                let tip_note = spell_tactical_note(non_flash);
                let tip_meta = format!("{pick_str} · {active_choice_label} · {rank_label}");
                let tip_title = pair_title.clone();
                let tip_icon = self.bv_lookup_icon(
                    self.catalog
                        .summoner_spells
                        .get(&non_flash)
                        .map(|s| s.icon_url.as_str()),
                    true,
                );

                let spell_badge = |sid: diff_types::SummonerSpellId, key_ch: &'static str| {
                    let info = self.catalog.summoner_spells.get(&sid);
                    let lbl = info
                        .map(|s| s.name.clone())
                        .unwrap_or_else(|| format!("Spell {}", sid.0));
                    let spell_sz = if wide { 34.0 } else { 30.0 };
                    div()
                        .relative()
                        .opacity(if active { 1.0 } else { 0.78 })
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            info.map(|s| s.icon_url.as_str()),
                            &lbl,
                            spell_sz,
                            5.0,
                            c_alpha(PATYNA_BASE, 0.0),
                            true,
                            true,
                        ))
                        .child(
                            div()
                                .absolute()
                                .right(px(-2.0))
                                .bottom(px(-2.0))
                                .px(px(3.0))
                                .rounded(px(2.0))
                                .bg(c(PATYNA_COAL))
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(9.0))
                                .text_color(c(PATYNA_TEXT_NUM))
                                .child(key_ch),
                        )
                };

                div()
                    .id(("bv-spell-opt", idx))
                    .px(px(16.0))
                    .py(px(9.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .when(active, |el| {
                        el.bg(linear_gradient(
                            90.0,
                            linear_color_stop(c(PATYNA_SELECTED_ROW), 0.0),
                            linear_color_stop(c_alpha(PATYNA_SELECTED_ROW, 0.0), 1.0),
                        ))
                    })
                    .when(!active, |el| el.hover(|s| s.bg(patyna_selected())))
                    .tooltip(move |window, cx| {
                        let ttl = tip_title.clone();
                        let meta = tip_meta.clone();
                        let ic = tip_icon.clone();
                        Tooltip::element(move |_, _| {
                            div()
                                .w(px(274.0))
                                .rounded(px(8.0))
                                .bg(c(PATYNA_POPUP_BG))
                                .border_1()
                                .border_color(patyna_popup_border())
                                .p(px(12.0))
                                .shadow(vec![BoxShadow {
                                    color: black_a(0.62),
                                    offset: point(px(0.0), px(10.0)),
                                    blur_radius: px(28.0),
                                    spread_radius: px(0.0),
                                    inset: false,
                                }])
                                .flex()
                                .flex_col()
                                .gap(px(7.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .when_some(ic.clone(), |r, im| {
                                            r.child(
                                                img(im)
                                                    .w(px(26.0))
                                                    .h(px(26.0))
                                                    .rounded(px(4.0))
                                                    .object_fit(ObjectFit::Cover),
                                            )
                                        })
                                        .child(
                                            div()
                                                .font_family(FONT_DISPLAY)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_size(px(14.0))
                                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                                .child(ttl.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(c(PATYNA_TEXT_NUM))
                                        .child(tip_note),
                                )
                                .child(
                                    div()
                                        .pt(px(7.0))
                                        .border_t_1()
                                        .border_color(patyna_border())
                                        .font_family(FONT_MONO)
                                        .text_size(px(11.0))
                                        .text_color(c(PATYNA_TEXT_SECONDARY))
                                        .child(meta.clone()),
                                )
                                .into_any_element()
                        })
                        .build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.champ_comparing_original || this.champ_selected_spell_idx == idx {
                            return;
                        }
                        this.champ_push_undo();
                        this.champ_selected_spell_idx = idx;
                        this.champ_synced_runes = false;
                        this.champ_imported_build = false;
                        this.draft_sheet_synced = false;
                        cx.notify();
                    }))
                    .child(spell_badge(ordered[0], "D"))
                    .child(spell_badge(ordered[1], "F"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .ml(px(3.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.5))
                                    .text_color(if active {
                                        c(PATYNA_ACCENT)
                                    } else {
                                        c(PATYNA_TEXT_SECONDARY)
                                    })
                                    .child(pair_title),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.5))
                                    .text_color(if active {
                                        c(PATYNA_TEXT_NUM)
                                    } else {
                                        c(PATYNA_TEXT_MUTED)
                                    })
                                    .child(pick_str),
                            ),
                    )
                    .when(active, |el| {
                        el.child(
                            svg()
                                .path("diff/icon-check.svg")
                                .size(px(14.0))
                                .flex_shrink_0()
                                .text_color(c(PATYNA_ACCENT)),
                        )
                    })
            }));

        div()
            .flex()
            .flex_col()
            .pb(px(14.0))
            .child(
                self.bv_section_head(
                    "Builds",
                    Some(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child("WIN RATE")
                            .into_any_element(),
                    ),
                ),
            )
            .child(builds_list)
            .child(div().h(px(if wide { 18.0 } else { 10.0 })))
            .child(self.bv_section_head("Spells", Some(swap_btn.into_any_element())))
            .child(spells_list)
            .into_any_element()
    }

    fn bv_render_overview_middle(
        &self,
        build: &ChampionBuild,
        champ_key: Option<&str>,
        compact: bool,
        wide: bool,
        comparing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let primary_style = build.runes.primary_style_id;
        let sub_style = build.runes.sub_style_id;

        let base_perks = &build.runes.selected_perk_ids;
        let active_perks: Vec<RuneId> = if comparing {
            base_perks.clone()
        } else {
            self.champ_custom_perks
                .clone()
                .unwrap_or_else(|| base_perks.clone())
        };
        let runes_dirty =
            !comparing && count_rune_diffs(base_perks, self.champ_custom_perks.as_deref()) > 0;

        // Preserve Riot's canonical runesReforged slot order (never sort by rune ID,
        // which scrambles newer runes like Grisly Mementos / Axiom Arcanist across rows!).
        let primary_rows = self
            .catalog
            .runes_by_style
            .get(&primary_style)
            .map(|list| split_rune_style_rows(list))
            .unwrap_or_else(|| (Vec::new(), Vec::new()));
        let sub_list = self
            .catalog
            .runes_by_style
            .get(&sub_style)
            .map(Vec::as_slice);
        let sub_rows = sub_list
            .map(split_rune_style_rows)
            .unwrap_or_else(|| (Vec::new(), Vec::new()));

        let minor_sz = if compact {
            34.0
        } else if wide {
            45.0
        } else {
            38.0
        };
        let shard_sz = if compact {
            24.0
        } else if wide {
            29.0
        } else {
            25.0
        };
        let tree_gap = if wide { 19.0 } else { 14.0 };
        let sub_gap = if wide { 18.0 } else { 13.0 };

        // Primary path includes the keystone row.
        let mut primary_tree = div()
            .flex_1()
            .max_w(px(270.0))
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(tree_gap))
            .child(self.bv_path_strip(primary_style, None, wide))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap(px(4.0))
                    .children(primary_rows.0.iter().map(|r| {
                        let sel = active_perks.first() == Some(&r.id);
                        let keystone_sz = keystone_size(primary_rows.0.len(), compact, wide, sel);
                        let changed = !comparing
                            && sel
                            && is_rune_changed(base_perks, &active_perks, 0, false, r.id);
                        let replaced = if sel {
                            None
                        } else {
                            rune_replaced_by(&active_perks, sub_list, 0, false, r.id)
                        };
                        let rid = r.id;
                        let rname = r.name.clone();
                        let rdesc = r.short_desc.clone();
                        let tip_view = cx.entity().downgrade();
                        div()
                            .id(SharedString::from(format!("bv-rune-{}", r.id.0)))
                            .cursor_pointer()
                            .on_click(make_rune_listener(r.id, 0, false, cx))
                            .tooltip(move |window, cx| {
                                let name_c = rname.clone();
                                let desc_c = rdesc.clone();
                                let weak = tip_view.clone();
                                Tooltip::element(move |_, cx| {
                                    weak.upgrade()
                                        .map(|e| {
                                            e.read(cx)
                                                .bv_rune_tooltip(rid, &name_c, &desc_c, replaced)
                                        })
                                        .unwrap_or_else(|| div().into_any_element())
                                })
                                .build(window, cx)
                            })
                            .child(self.bv_rune_icon(r, keystone_sz, sel, changed))
                    })),
            );

        for (t_idx, tier) in primary_rows.1.iter().take(3).enumerate() {
            primary_tree = primary_tree.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap(px(6.0))
                    .children(tier.iter().map(|r| {
                        let slot_idx = t_idx + 1;
                        let sel = active_perks.get(slot_idx) == Some(&r.id)
                            || active_perks
                                .get(1..4)
                                .is_some_and(|slice| slice.contains(&r.id));
                        let changed = !comparing
                            && sel
                            && is_rune_changed(base_perks, &active_perks, slot_idx, false, r.id);
                        let replaced = if sel {
                            None
                        } else {
                            rune_replaced_by(&active_perks, sub_list, slot_idx, false, r.id)
                        };
                        let rid = r.id;
                        let rname = r.name.clone();
                        let rdesc = r.short_desc.clone();
                        let tip_view = cx.entity().downgrade();
                        div()
                            .id(SharedString::from(format!("bv-rune-{t_idx}-{}", r.id.0)))
                            .cursor_pointer()
                            .on_click(make_rune_listener(r.id, slot_idx, false, cx))
                            .tooltip(move |window, cx| {
                                let name_c = rname.clone();
                                let desc_c = rdesc.clone();
                                let weak = tip_view.clone();
                                Tooltip::element(move |_, cx| {
                                    weak.upgrade()
                                        .map(|e| {
                                            e.read(cx)
                                                .bv_rune_tooltip(rid, &name_c, &desc_c, replaced)
                                        })
                                        .unwrap_or_else(|| div().into_any_element())
                                })
                                .build(window, cx)
                            })
                            .child(self.bv_rune_icon(r, minor_sz, sel, changed))
                    })),
            );
        }

        // Secondary tree + ALL 3 FULL ROWS OF STAT SHARDS (9 icons)
        let mut sub_tree = div()
            .flex_1()
            .max_w(px(270.0))
            .min_w_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(sub_gap))
            .child(self.bv_path_strip(sub_style, Some(primary_style), wide));

        for (t_idx, tier) in sub_rows.1.iter().take(3).enumerate() {
            sub_tree = sub_tree.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_around()
                    .gap(px(6.0))
                    .children(tier.iter().map(|r| {
                        let sel = active_perks.get(4) == Some(&r.id)
                            || active_perks.get(5) == Some(&r.id);
                        let changed = !comparing
                            && sel
                            && is_rune_changed(base_perks, &active_perks, t_idx, true, r.id);
                        let replaced = if sel {
                            None
                        } else {
                            rune_replaced_by(&active_perks, sub_list, t_idx, true, r.id)
                        };
                        let rid = r.id;
                        let rname = r.name.clone();
                        let rdesc = r.short_desc.clone();
                        let tip_view = cx.entity().downgrade();
                        div()
                            .id(SharedString::from(format!("bv-subrune-{t_idx}-{}", r.id.0)))
                            .cursor_pointer()
                            .on_click(make_rune_listener(r.id, t_idx, true, cx))
                            .tooltip(move |window, cx| {
                                let name_c = rname.clone();
                                let desc_c = rdesc.clone();
                                let weak = tip_view.clone();
                                Tooltip::element(move |_, cx| {
                                    weak.upgrade()
                                        .map(|e| {
                                            e.read(cx)
                                                .bv_rune_tooltip(rid, &name_c, &desc_c, replaced)
                                        })
                                        .unwrap_or_else(|| div().into_any_element())
                                })
                                .build(window, cx)
                            })
                            .child(self.bv_rune_icon(r, minor_sz, sel, changed))
                    })),
            );
        }

        // Stat shards: 3 rows × 3 selectable shard icons (Blitz / V5 style)
        let mut shards_box = div().w_full().pt(px(6.0)).flex().flex_col().gap(px(7.0));
        for (row_idx, row) in SHARD_ROWS.iter().enumerate() {
            let slot_idx = 6 + row_idx;
            let active_shard = active_perks.get(slot_idx).copied().unwrap_or(row[0].0);
            shards_box = shards_box.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(16.0))
                    .children(
                        row.iter()
                            .enumerate()
                            .map(|(col_idx, &(sid, desc, short))| {
                                let sel = active_shard == sid;
                                let changed = !comparing
                                    && sel
                                    && is_rune_changed(
                                        base_perks,
                                        &active_perks,
                                        slot_idx,
                                        false,
                                        sid,
                                    );
                                let replaced = if sel { None } else { Some(active_shard) };
                                let icon_url =
                                    self.catalog.runes.get(&sid).map(|r| r.icon_url.clone());
                                let draw_sz = if sel { shard_sz } else { shard_sz * 0.86 };
                                let inner: AnyElement = match icon_url
                                    .as_deref()
                                    .and_then(|u| self.bv_lookup_icon(Some(u), false))
                                {
                                    Some(im) => img(im)
                                        .w(px(draw_sz))
                                        .h(px(draw_sz))
                                        .object_fit(ObjectFit::Contain)
                                        .into_any_element(),
                                    None => div()
                                        .w(px(draw_sz))
                                        .h(px(draw_sz))
                                        .rounded_full()
                                        .bg(c(PATYNA_SURFACE))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_size(px(8.5))
                                        .text_color(if sel {
                                            c(PATYNA_ACCENT)
                                        } else {
                                            c(PATYNA_TEXT_SECONDARY)
                                        })
                                        .child(short)
                                        .into_any_element(),
                                };

                                let tip_view = cx.entity().downgrade();
                                div()
                                    .id(SharedString::from(format!("bv-shard-{row_idx}-{col_idx}")))
                                    .relative()
                                    .w(px(shard_sz))
                                    .h(px(shard_sz))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .opacity(if sel { 1.0 } else { 0.42 })
                                    .hover(|s| s.opacity(1.0))
                                    .tooltip(move |window, cx| {
                                        let weak = tip_view.clone();
                                        Tooltip::element(move |_, cx| {
                                            weak.upgrade()
                                                .map(|e| {
                                                    e.read(cx)
                                                        .bv_rune_tooltip(sid, desc, desc, replaced)
                                                })
                                                .unwrap_or_else(|| div().into_any_element())
                                        })
                                        .build(window, cx)
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.champ_comparing_original {
                                            return;
                                        }
                                        let Some(b) = this.active_build_for_editor() else {
                                            return;
                                        };
                                        let current = this
                                            .champ_custom_perks
                                            .clone()
                                            .unwrap_or_else(|| b.runes.selected_perk_ids.clone());
                                        let next = apply_rune_selection(
                                            &current, None, slot_idx, false, sid,
                                        );
                                        if next == current {
                                            return;
                                        }
                                        this.champ_push_undo();
                                        this.champ_custom_perks = Some(next);
                                        this.champ_synced_runes = false;
                                        this.champ_imported_build = false;
                                        this.draft_sheet_synced = false;
                                        cx.notify();
                                    }))
                                    .child(inner)
                                    .when(sel && changed, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .bottom(px(-3.0))
                                                .left(px((shard_sz - 12.0) * 0.5))
                                                .w(px(12.0))
                                                .h(px(2.0))
                                                .rounded(px(1.0))
                                                .bg(c(PATYNA_ACCENT)),
                                        )
                                    })
                            }),
                    ),
            );
        }
        sub_tree = sub_tree.child(shards_box);

        // Reset button in Runes header
        let reset_btn = div()
            .id("bv-runes-reset")
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .flex()
            .items_center()
            .gap(px(5.0))
            .font_family(FONT_SANS)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_size(px(11.5))
            .when(runes_dirty, |el| {
                el.cursor_pointer()
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .hover(|s| s.text_color(c(PATYNA_ACCENT)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.champ_push_undo();
                        this.champ_custom_perks = None;
                        this.champ_synced_runes = false;
                        this.champ_imported_build = false;
                        this.draft_sheet_synced = false;
                        cx.notify();
                    }))
            })
            .when(!runes_dirty, |el| {
                el.opacity(0.45).text_color(c(PATYNA_TEXT_SECONDARY))
            })
            .child(
                svg()
                    .path("diff/icon-rotate.svg")
                    .size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY)),
            )
            .child("Reset");

        // ── Skill Priority bar + Floating 1-18 Skill Order Popup (#order5) ──
        let max_order = compute_skill_priority(&build.skill_order);
        let popup_open =
            !comparing && (self.champ_skill_popup_pinned || self.champ_skill_popup_hovered);

        let skill_icons_row = div().flex().items_center().gap(px(6.0)).children(
            max_order.iter().enumerate().flat_map(|(i, &sk)| {
                let letter = match sk {
                    SkillKey::Q => "Q",
                    SkillKey::W => "W",
                    SkillKey::E => "E",
                    SkillKey::R => "R",
                };
                let url = champ_key.map(|k| ability_icon_url(k, sk, &build.patch));
                let icon_box = div()
                    .relative()
                    .child(game_icon(
                        &self.image_cache,
                        &self.rt,
                        url.as_deref(),
                        letter,
                        28.0,
                        4.0,
                        c_alpha(PATYNA_BASE, 0.0),
                        true,
                        true,
                    ))
                    .child(
                        div()
                            .absolute()
                            .right(px(-2.0))
                            .bottom(px(-2.0))
                            .px(px(3.0))
                            .rounded(px(2.0))
                            .bg(c(PATYNA_COAL))
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(9.0))
                            .text_color(c(PATYNA_ACCENT))
                            .child(letter),
                    );
                let mut parts: Vec<AnyElement> = vec![icon_box.into_any_element()];
                if i + 1 < max_order.len() {
                    parts.push(
                        div()
                            .text_size(px(13.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child("›")
                            .into_any_element(),
                    );
                }
                parts
            }),
        );

        let skill_popup = if popup_open {
            Some(self.bv_render_skill_order_popup(build, champ_key, &max_order, wide, cx))
        } else {
            None
        };

        let priority_bar = div()
            .relative()
            .mx(px(10.0))
            .mt(px(14.0))
            .mb(px(8.0))
            .child(
                div()
                    .id("bv-skill-priority-trigger")
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(5.0))
                    .bg(if popup_open {
                        c(PATYNA_SURFACE)
                    } else {
                        c_alpha(PATYNA_BASE, 0.0)
                    })
                    .hover(|s| s.bg(c(PATYNA_SURFACE)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        this.champ_skill_popup_hovered = *hovered;
                        if !*hovered {
                            this.champ_skill_hovered_level = None;
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.champ_comparing_original {
                            return;
                        }
                        this.champ_skill_popup_pinned = !this.champ_skill_popup_pinned;
                        if !this.champ_skill_popup_pinned {
                            this.champ_skill_popup_hovered = false;
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(12.5))
                            .text_color(if popup_open {
                                c(PATYNA_ACCENT)
                            } else {
                                c(PATYNA_TEXT_SECONDARY)
                            })
                            .child("Skill priority"),
                    )
                    .child(skill_icons_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(if popup_open {
                                c(PATYNA_ACCENT)
                            } else {
                                c(PATYNA_TEXT_SECONDARY)
                            })
                            .child("1–18")
                            .child(
                                svg()
                                    .path(if popup_open {
                                        "diff/icon-chevron-down.svg"
                                    } else {
                                        "diff/icon-arrow-up.svg"
                                    })
                                    .size(px(12.0))
                                    .text_color(if popup_open {
                                        c(PATYNA_ACCENT)
                                    } else {
                                        c(PATYNA_TEXT_SECONDARY)
                                    }),
                            ),
                    ),
            )
            .when_some(skill_popup, |el, pop| {
                el.child(deferred(pop).with_priority(4))
            });

        div()
            .h_full()
            .bg(linear_gradient(
                180.0,
                linear_color_stop(c(PATYNA_MID_TOP), 0.0),
                linear_color_stop(c(PATYNA_MID_BOT), 1.0),
            ))
            .flex()
            .flex_col()
            .child(self.bv_section_head("Runes", Some(reset_btn.into_any_element())))
            .child(
                div()
                    .flex_none()
                    .px(px(if wide { 18.0 } else { 12.0 }))
                    .py(px(if wide { 14.0 } else { 6.0 }))
                    .flex()
                    .items_start()
                    .justify_center()
                    .gap(px(if wide { 20.0 } else { 12.0 }))
                    .child(primary_tree)
                    .child(sub_tree),
            )
            .child(priority_bar)
            .into_any_element()
    }

    fn bv_render_skill_order_popup(
        &self,
        build: &ChampionBuild,
        champ_key: Option<&str>,
        max_order: &[SkillKey; 3],
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hovered_lvl = self.champ_skill_hovered_level;
        let prio_str = format!(
            "{:?} › {:?} › {:?}",
            max_order[0], max_order[1], max_order[2]
        );

        let header_row = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(div().w(px(46.0)))
            .children((0..18).map(|lvl| {
                let tracked = hovered_lvl == Some(lvl);
                let is_ult = build.skill_order.get(lvl) == Some(&SkillKey::R);
                div()
                    .id(("bv-sk-hd", lvl))
                    .flex_1()
                    .h(px(20.0))
                    .rounded(px(2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(FONT_MONO)
                    .text_size(px(10.0))
                    .when(tracked, |el| {
                        el.bg(c(PATYNA_SKILL_TRACK_BG)).text_color(c(PATYNA_ACCENT))
                    })
                    .when(!tracked, |el| {
                        el.text_color(if is_ult {
                            c(PATYNA_TIER_S_PLUS)
                        } else {
                            c(PATYNA_TEXT_SECONDARY)
                        })
                    })
                    .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                        if *h {
                            this.champ_skill_hovered_level = Some(lvl);
                            cx.notify();
                        }
                    }))
                    .child((lvl + 1).to_string())
            }));

        let mut rows = vec![header_row.into_any_element()];
        for skill in [SkillKey::Q, SkillKey::W, SkillKey::E, SkillKey::R] {
            let letter = match skill {
                SkillKey::Q => "Q",
                SkillKey::W => "W",
                SkillKey::E => "E",
                SkillKey::R => "R",
            };
            let url = champ_key.map(|k| ability_icon_url(k, skill, &build.patch));
            let label_cell = div()
                .w(px(46.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(game_icon(
                    &self.image_cache,
                    &self.rt,
                    url.as_deref(),
                    letter,
                    22.0,
                    4.0,
                    c_alpha(PATYNA_BASE, 0.0),
                    true,
                    true,
                ))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(11.0))
                        .text_color(c(PATYNA_TEXT_NUM))
                        .child(letter),
                );

            let mut row = div().flex().items_center().gap(px(3.0)).child(label_cell);
            for lvl in 0..18 {
                let picked = build.skill_order.get(lvl) == Some(&skill);
                let tracked = hovered_lvl == Some(lvl);
                row = row.child(
                    div()
                        .id(SharedString::from(format!("bv-sk-{letter}-{lvl}")))
                        .flex_1()
                        .h(px(24.0))
                        .rounded(px(3.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(11.0))
                        .on_hover(cx.listener(move |this, h: &bool, _, cx| {
                            if *h {
                                this.champ_skill_hovered_level = Some(lvl);
                                cx.notify();
                            }
                        }))
                        .when(picked && tracked, |el| {
                            el.bg(c(PATYNA_ACCENT)).text_color(c(PATYNA_BASE))
                        })
                        .when(picked && !tracked && skill == SkillKey::R, |el| {
                            el.bg(c(PATYNA_SKILL_ULT_BG))
                                .text_color(c(PATYNA_TIER_S_PLUS))
                        })
                        .when(picked && !tracked && skill != SkillKey::R, |el| {
                            el.bg(c(PATYNA_SKILL_UP_BG))
                                .text_color(c(PATYNA_SKILL_UP_FG))
                        })
                        .when(!picked && tracked, |el| el.bg(c(PATYNA_SKILL_TRACK_BG)))
                        .when(!picked && !tracked, |el| el.bg(c(PATYNA_SKILL_CELL)))
                        .child(if picked { letter } else { "" }),
                );
            }
            rows.push(row.into_any_element());
        }

        div()
            .id("bv-skill-order-popup")
            .absolute()
            .bottom(px(50.0))
            .when(wide, |el| el.left_0().right_0())
            .when(!wide, |el| el.left(px(-64.0)).w(px(600.0)))
            .p(px(14.0))
            .rounded(px(8.0))
            .bg(c(PATYNA_POPUP_BG))
            .border_1()
            .border_color(patyna_popup_border())
            .shadow(vec![BoxShadow {
                color: black_a(0.68),
                offset: point(px(0.0), px(13.0)),
                blur_radius: px(36.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.champ_skill_popup_hovered = *hovered;
                if !*hovered {
                    this.champ_skill_hovered_level = None;
                }
                cx.notify();
            }))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .mb(px(6.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(14.5))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child("Skill order"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(11.5))
                                    .text_color(c(PATYNA_ACCENT))
                                    .child(prio_str),
                            )
                            .when(self.champ_skill_popup_pinned, |el| {
                                el.child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(10.0))
                                        .text_color(c(PATYNA_TEXT_SECONDARY))
                                        .child("PINNED"),
                                )
                            }),
                    ),
            )
            .children(rows)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn bv_render_overview_right(
        &self,
        base_route: &model::ItemRoute,
        base_slots: &[Option<ItemId>; 6],
        eff_slots: &[Option<ItemId>; 6],
        has_custom_route: bool,
        wide: bool,
        comparing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let all_items_btn = div()
            .id("bv-goto-items")
            .px(px(6.0))
            .py(px(3.0))
            .rounded(px(4.0))
            .cursor_pointer()
            .font_family(FONT_SANS)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_size(px(11.5))
            .text_color(c(PATYNA_TEXT_SECONDARY))
            .hover(|s| s.text_color(c(PATYNA_ACCENT)))
            .on_click(cx.listener(|this, _, _, cx| {
                if this.champ_comparing_original {
                    return;
                }
                if this.nav.current().tab == crate::models::AppTab::Draft {
                    this.draft_setup_tab = crate::models::DraftSetupTab::Items;
                } else {
                    this.champ_tab = ChampionTab::Items;
                }
                cx.notify();
            }))
            .child("All items →");

        let core_items: Vec<(ItemId, bool)> = (0..3)
            .filter_map(|i| {
                let id = eff_slots[i]?;
                let changed = !comparing && has_custom_route && base_slots[i] != Some(id);
                Some((id, changed))
            })
            .collect();
        let late_items: Vec<(ItemId, bool)> = (3..6)
            .filter_map(|i| {
                let id = eff_slots[i]?;
                let changed = !comparing && has_custom_route && base_slots[i] != Some(id);
                Some((id, changed))
            })
            .collect();
        let starter_items: Vec<(ItemId, bool)> = base_route
            .starter
            .iter()
            .take(3)
            .map(|&id| (id, false))
            .collect();
        let used_set: std::collections::HashSet<ItemId> =
            eff_slots.iter().flatten().copied().collect();
        let situ_items: Vec<(ItemId, bool)> = base_route
            .situational
            .iter()
            .copied()
            .filter(|id| !used_set.contains(id))
            .take(4)
            .map(|id| (id, false))
            .collect();

        let item_sz = if wide { 46.0 } else { 40.0 };
        let render_group = |label: &'static str,
                            items: Vec<(ItemId, bool)>,
                            show_arrows: bool,
                            show_gold: bool| {
            let total_gold: u32 = items
                .iter()
                .map(|(id, _)| self.catalog.items.get(id).map(|i| i.gold).unwrap_or(0))
                .sum();
            let mut row = div()
                .flex()
                .items_center()
                .gap(px(if wide { 9.0 } else { 7.0 }));
            let len = items.len();
            for (i, (id, changed)) in items.into_iter().enumerate() {
                let tip_view = cx.entity().downgrade();
                row = row.child(
                    div()
                        .id(SharedString::from(format!(
                            "bv-ov-item-{label}-{i}-{}",
                            id.0
                        )))
                        .relative()
                        .cursor_pointer()
                        .tooltip(move |window, cx| {
                            let weak = tip_view.clone();
                            Tooltip::element(move |_, cx| {
                                weak.upgrade()
                                    .map(|e| e.read(cx).bv_item_tooltip(id))
                                    .unwrap_or_else(|| div().into_any_element())
                            })
                            .build(window, cx)
                        })
                        .child(self.bv_item_icon(id, item_sz, 5.0, false))
                        .when(changed, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom(px(-5.0))
                                    .left(px((item_sz - 20.0) * 0.5))
                                    .w(px(20.0))
                                    .h(px(2.0))
                                    .rounded(px(1.0))
                                    .bg(c(PATYNA_ACCENT)),
                            )
                        }),
                );
                if show_arrows && i + 1 < len {
                    row = row.child(
                        div()
                            .text_size(px(14.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child("›"),
                    );
                }
            }

            div()
                .px(px(18.0))
                .pb(px(if wide { 24.0 } else { 18.0 }))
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
                                .font_family(FONT_MONO)
                                .text_size(px(10.5))
                                .text_color(c(PATYNA_TEXT_SECONDARY))
                                .child(label.to_uppercase()),
                        )
                        .when(show_gold && total_gold > 0, |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.0))
                                    .text_color(c(PATYNA_GOLD_TEXT))
                                    .child(
                                        div()
                                            .w(px(7.0))
                                            .h(px(7.0))
                                            .rounded_full()
                                            .bg(c(PATYNA_GOLD_COIN)),
                                    )
                                    .child(format!("{}g", fmt_int(total_gold))),
                            )
                        }),
                )
                .child(row)
        };

        let mut col = div().flex().flex_col().child(self.bv_section_head(
            if has_custom_route {
                "Your path"
            } else {
                "Items"
            },
            Some(all_items_btn.into_any_element()),
        ));

        if !starter_items.is_empty() {
            col = col.child(render_group("Starting items", starter_items, false, true));
        }
        if !core_items.is_empty() {
            col = col.child(render_group("Core build", core_items, true, true));
        }
        if !late_items.is_empty() {
            col = col.child(render_group("Late game", late_items, true, true));
        }
        if !situ_items.is_empty() {
            col = col.child(render_group("Situational", situ_items, false, false));
        }
        col.into_any_element()
    }
}

fn ability_icon_url(champ_key: &str, skill: SkillKey, patch: &str) -> String {
    let letter = match skill {
        SkillKey::Q => "Q",
        SkillKey::W => "W",
        SkillKey::E => "E",
        SkillKey::R => "R",
    };
    let file = if champ_key == "Ryze" && skill == SkillKey::Q {
        "RyzeQWrapper.png".to_string()
    } else {
        format!("{champ_key}{letter}.png")
    };
    format!(
        "https://ddragon.leagueoflegends.com/cdn/{}/img/spell/{}",
        normalize_ddragon_patch(patch),
        file
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overview_bounds_and_rune_hierarchy() {
        assert_eq!(column_width(1920.0, 0.0, true), 1240.0);
        assert_eq!(column_width(1024.0, 24.0, true), 1024.0);
        assert_eq!(column_width(1920.0, 0.0, false), 1651.0);
        for (compact, wide, minor, available) in [
            (true, false, 34.0, 162.0),
            (false, false, 38.0, 214.0),
            (false, true, 45.0, 248.0),
        ] {
            for count in [3, 4] {
                let size = keystone_size(count, compact, wide, true);
                let other = keystone_size(count, compact, wide, false);
                assert!(size >= minor * 1.4);
                assert!(size + (other + 4.0) * (count - 1) as f32 <= available);
            }
        }
    }
}
