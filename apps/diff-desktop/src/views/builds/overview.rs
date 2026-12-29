use super::*;

pub(super) struct OverviewRenderCtx<'a> {
    pub build: &'a ChampionBuild,
    pub choices: &'a [BuildChoice],
    pub selected_idx: usize,
    pub accent: u32,
    pub is_ranked: bool,
    pub champ_key: Option<&'a str>,
    pub gap: f32,
    pub right_col_w: f32,
}

impl DiffDesktopShell {
    pub(super) fn bv_render_overview(
        &self,
        ctx: OverviewRenderCtx<'_>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let OverviewRenderCtx {
            build,
            choices,
            selected_idx,
            accent,
            is_ranked,
            champ_key,
            gap,
            right_col_w,
        } = ctx;
        let active_choice = choices.get(selected_idx);
        let route = item_route(build, active_choice);

        // ── Build choice cards ──
        let choices_el =
            if choices.is_empty() {
                None
            } else {
                Some(div().grid().grid_cols(3).gap(px(12.0)).children(
                    choices.iter().enumerate().map(|(idx, choice)| {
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
                            .hover(|s| s.border_color(white_a(0.15)).bg(c(SURFACE_2)))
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
                                    .text_color(if active { c(TEXT_PRIMARY) } else { c(0xd4d4d8) })
                                    .child(svg().path(choice.icon).size(px(14.0)).text_color(
                                        if active { c(accent) } else { c(TEXT_SECONDARY) },
                                    ))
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
                                    .child(div().flex().items_center().gap(px(5.0)).children(
                                        choice.items.iter().take(3).map(|&id| {
                                            self.bv_item_icon(
                                                id,
                                                34.0,
                                                6.0,
                                                self.champ_hovered_item == Some(id),
                                            )
                                        }),
                                    ))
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
                    }),
                ))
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
        let keystone_info = active_perks
            .first()
            .and_then(|rid| self.catalog.runes.get(rid));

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
        let normal_rune = if gap > 20.0 {
            33.0
        } else if gap > 16.0 {
            30.0
        } else {
            28.0
        };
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
                        let selected = active_perks.get(4) == Some(&r.id)
                            || active_perks.get(5) == Some(&r.id);
                        div()
                            .id(SharedString::from(format!(
                                "bv-subrune-{}-{}",
                                t_idx, r.id.0
                            )))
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
                    let meta = row
                        .iter()
                        .find(|(id, _, _)| *id == shard_id)
                        .unwrap_or(&row[0]);
                    let icon_url = self
                        .catalog
                        .runes
                        .get(&shard_id)
                        .map(|r| r.icon_url.clone());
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
                                    match self.image_cache.get_or_request_uncropped(&url, &self.rt)
                                    {
                                        ImageLookup::Ready(render_img) => img(render_img)
                                            .size_full()
                                            .object_fit(gpui::ObjectFit::Contain)
                                            .into_any_element(),
                                        _ => div().into_any_element(),
                                    },
                                ),
                            )
                            .when(icon_url_is_missing(&self.catalog, shard_id), |el| {
                                el.child(short)
                            })
                        })
                        .when(
                            self.catalog
                                .runes
                                .get(&shard_id)
                                .and_then(|r| {
                                    if r.icon_url.is_empty() {
                                        None
                                    } else {
                                        Some(())
                                    }
                                })
                                .is_none(),
                            |el| el.child(short),
                        )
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
        let item_size = if gap > 20.0 {
            46.0
        } else if vp_w_gap(gap) {
            41.0
        } else {
            36.0
        };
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
                                    self.bv_item_icon(
                                        id,
                                        starter_size,
                                        6.0,
                                        self.champ_hovered_item == Some(id),
                                    )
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
                    .child(self.bv_item_icon(
                        *id,
                        item_size,
                        8.0,
                        self.champ_hovered_item == Some(*id),
                    ))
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
                    .child(
                        self.bv_section_head(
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
                        ),
                    )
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
                                            i.name.split(' ').take(2).collect::<Vec<_>>().join(" ")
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
        let skillmap_header = div()
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(div().w(px(26.0)))
            .children((0..18).map(|i| {
                let is_ult = build.skill_order.get(i).is_some_and(|s| *s == SkillKey::R);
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
                let picked = build.skill_order.get(lvl).is_some_and(|s| *s == skill);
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
                            el.child(div().w(px(2.0)).h(px(2.0)).rounded_full().bg(white_a(0.16)))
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
                let mut items: Vec<AnyElement> = vec![
                    div()
                        .text_color(if i == 0 { c(accent) } else { c(TEXT_PRIMARY) })
                        .child(letter)
                        .into_any_element(),
                ];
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
                let col_color = if bad {
                    c(ACCENT_RED)
                } else {
                    c(ACCENT_EMERALD)
                };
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
                    let row =
                        div()
                            .id(SharedString::from(format!(
                                "bv-opp-{title}-{}",
                                m.opponent_id.0
                            )))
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
                                div().w(px(64.0)).h(px(6.0)).bg(white_a(0.10)).child(
                                    div()
                                        .h_full()
                                        .w(px((64.0 * (delta.abs() * 20.0).min(100.0) / 100.0)
                                            .max(2.0)))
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
                    .child(
                        self.bv_section_head(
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
                        ),
                    )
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
}
