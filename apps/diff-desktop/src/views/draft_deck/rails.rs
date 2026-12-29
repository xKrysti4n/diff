use super::*;

impl DiffDesktopShell {
    pub(super) fn render_draft_rail(
        &self,
        is_enemy: bool,
        vp_w: f32,
        root_h: f32,
        preview_champion: Option<(Role, ChampionId)>,
        base_win_prob: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slots: &[DraftSlot] = if is_enemy {
            &self.draft.enemies
        } else {
            &self.draft.allies
        };
        let bans: &[ChampionId] = if is_enemy {
            &self.draft.enemy_bans
        } else {
            &self.draft.ally_bans
        };
        let is_live = self.snapshot.draft.is_some();
        let ban_phase = self.draft_phase_tab == DraftPhaseTab::Ban;
        let rail_w = (vp_w * 0.152).clamp(168.0, 266.0);
        let band_h = (root_h * 0.106).clamp(68.0, 102.0);
        let bans_h = (root_h * 0.072).clamp(52.0, 66.0);
        let small = vp_w <= 1250.0;
        let team_hex = if is_enemy { 0xfb7185 } else { 0x60a5fa };
        let locked_count = slots.iter().filter(|s| s.champion_id.is_some()).count();
        let side_key = if is_enemy { "enemy" } else { "ally" };
        let pad_x = if small {
            10.0
        } else {
            (vp_w * 0.0115).clamp(10.0, 18.0)
        };

        // â”€â”€ Header band â”€â”€
        let header_left = div()
            .flex()
            .flex_col()
            .min_w(px(0.0))
            .when(is_enemy, |el| el.items_end())
            .child(
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(if small {
                        13.0
                    } else {
                        (vp_w * 0.011).clamp(14.0, 18.0)
                    }))
                    .text_color(c(TEXT_PRIMARY))
                    .child(if is_enemy { "Enemies" } else { "Your team" }),
            )
            .child(
                div()
                    .mt(px(3.0))
                    .text_size(px(if small { 10.0 } else { 11.0 }))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(c(TEXT_SECONDARY))
                    .child(if ban_phase {
                        "Ban phase".to_string()
                    } else {
                        format!("{locked_count} / 5 locked")
                    }),
            )
            .when(!is_enemy && !ban_phase && locked_count > 0, |el| {
                let dmg = self
                    .draft_analyzed
                    .as_ref()
                    .unwrap_or(&self.draft)
                    .ally_damage
                    .clone();
                match dmg {
                    Some(d) => el.child(
                        div()
                            .mt(px(6.0))
                            .w(px(if small { 54.0 } else { 68.0 }))
                            .h(px(3.0))
                            .rounded_full()
                            .overflow_hidden()
                            .flex()
                            .bg(white_a(0.08))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((d.physical_pct / 100.0).clamp(0.0, 1.0)))
                                    .bg(c(ACCENT_GOLD)),
                            )
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((d.magic_pct / 100.0).clamp(0.0, 1.0)))
                                    .bg(c(0x60a5fa)),
                            )
                            .child(
                                div()
                                    .h_full()
                                    .w(relative((d.true_pct / 100.0).clamp(0.0, 1.0)))
                                    .bg(c(0xe4e4e7)),
                            ),
                    ),
                    None => el,
                }
            });

        let pct_el = div()
            .font_family(FONT_DISPLAY)
            .font_weight(gpui::FontWeight::BOLD)
            .text_size(px(if small {
                20.0
            } else {
                (vp_w * 0.0205).clamp(22.0, 33.0)
            }))
            .text_color(c(team_hex))
            .child(if ban_phase {
                "â€”".to_string()
            } else {
                fmt_pct(base_win_prob)
            });

        let header = div()
            .h(px(band_h))
            .flex_shrink_0()
            .px(px(pad_x))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .bg(linear_gradient(
                if is_enemy { 230.0 } else { 130.0 },
                linear_color_stop(c_alpha(team_hex, 0.09), 0.0),
                linear_color_stop(c_alpha(team_hex, 0.0), 0.8),
            ));
        let header = if is_enemy {
            header.child(pct_el).child(header_left)
        } else {
            header.child(header_left).child(pct_el)
        };

        // â”€â”€ 5 Role lanes â”€â”€
        let mut lanes = div().flex().flex_col().flex_1().min_h(px(0.0));
        for (idx, r) in ROLES_FIVE.iter().copied().enumerate() {
            let slot = slots.get(idx);
            let locked_id = slot.and_then(|s| s.champion_id);
            let preview_id = if !is_enemy && !ban_phase {
                preview_champion.and_then(|(pr, cid)| if pr == r { Some(cid) } else { None })
            } else {
                None
            };
            let shown_id = locked_id.or(preview_id);
            let champ = shown_id.and_then(|cid| self.catalog.champions.get(&cid).cloned());
            let is_me = !is_enemy
                && (slot.is_some_and(|s| s.is_local_player) || r == self.draft_local_role);
            let is_active = !is_enemy && self.draft_active_role == r;
            let is_empty = champ.is_none();
            let is_previewing = locked_id.is_none() && preview_id.is_some();

            let sub_label: &'static str = if !is_enemy {
                if is_me {
                    if ban_phase {
                        "Intent"
                    } else if locked_id.is_some() {
                        "Locked in"
                    } else if is_previewing {
                        "Preview"
                    } else {
                        "Pick a champion"
                    }
                } else if !ban_phase {
                    if is_previewing {
                        "Ally preview"
                    } else if locked_id.is_none() {
                        "View suggestions â†’"
                    } else {
                        ""
                    }
                } else {
                    ""
                }
            } else {
                ""
            };

            let champ_name = champ.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| {
                if !is_enemy && !ban_phase {
                    "Suggest a pick".into()
                } else {
                    "Waitingâ€¦".into()
                }
            });

            let target = if is_enemy {
                DraftPickerTarget::EnemySlot(idx)
            } else {
                DraftPickerTarget::AllySlot(idx)
            };
            let side_key = if is_enemy { "enemy" } else { "ally" };
            let role_for_click = r;
            let locked_click = locked_id;
            let is_enemy_click = is_enemy;
            let is_live_click = is_live;

            let mut lane = div()
                .id(SharedString::from(format!("df-lane-{side_key}-{idx}")))
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .border_t_1()
                .border_color(white_a(0.088))
                .px(px(pad_x))
                .flex()
                .items_center()
                .when(is_enemy, |el| el.justify_end())
                .when(!is_enemy, |el| el.justify_start())
                .cursor_pointer()
                .group("draft-lane")
                .when(is_empty, |el| {
                    el.bg(linear_gradient(
                        if is_enemy { 235.0 } else { 125.0 },
                        linear_color_stop(c(SURFACE_2), 0.0),
                        linear_color_stop(c(SURFACE_1), 1.0),
                    ))
                })
                .when(!is_empty, |el| el.bg(c(SURFACE_1)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !is_enemy_click && !this.draft_phase_tab_is_ban() {
                        this.draft_active_role = role_for_click;
                        if this.draft_phase_tab != DraftPhaseTab::Pick {
                            this.draft_phase_tab = DraftPhaseTab::Pick;
                        }
                        this.draft_search.clear();
                        this.draft_search_input.update(cx, |s, cx| {
                            s.set_value("", window, cx);
                        });
                        this.draft_selected_champ = None;
                        this.draft_suggested_ally_role = None;
                        this.draft_dock_section = DraftDockSection::Top;
                        this.reanalyze_draft(cx);
                        this.load_draft_tier_list(cx);
                        cx.notify();
                    } else if !is_live_click {
                        this.open_palette(PaletteMode::DraftPick(target), window, cx);
                    }
                    let _ = locked_click;
                }));

            // High-res cover-cropped splash art with baked Obsidian fade (zero artifacts)
            if let Some(ch) = champ.as_ref() {
                let url = format!(
                    "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/{}_0.jpg",
                    ch.key
                );
                if let ImageLookup::Ready(ri) = self
                    .image_cache
                    .get_or_request_draft_lane(&url, is_enemy, &self.rt)
                {
                    lane = lane.child(
                        img(ri)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(gpui::ObjectFit::Cover),
                    );
                }
            }
            if is_active {
                lane = lane.child(div().absolute().inset_0().bg(c_alpha(0xa78bfa, 0.08)));
            }
            if is_active {
                lane = lane.child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(3.0))
                        .bg(c(0xa78bfa)),
                );
            }

            // Lane content
            lane = lane.child(
                div()
                    .relative()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .when(is_enemy, |el| el.items_end())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(if small { 9.0 } else { 10.0 }))
                            .when(is_active, |el| el.text_color(c(0xa78bfa)))
                            .when(!is_active, |el| el.text_color(c(0xd4d7e1)))
                            .child(
                                svg()
                                    .path(role_icon_path(r))
                                    .size(px(14.0))
                                    .text_color(if is_active { c(0xa78bfa) } else { c(0xd4d7e1) }),
                            )
                            .child(if is_me {
                                format!("{} Â· YOU", role_label(r).to_uppercase())
                            } else {
                                role_label(r).to_uppercase()
                            }),
                    )
                    .child(
                        div()
                            .mt(px(4.0))
                            .truncate()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(if is_empty {
                                if small {
                                    13.5
                                } else {
                                    (vp_w * 0.0115).clamp(14.0, 19.0)
                                }
                            } else if small {
                                15.0
                            } else {
                                (vp_w * 0.0142).clamp(16.0, 23.0)
                            }))
                            .text_color(if is_empty {
                                c(0xe4e4e7)
                            } else {
                                c(TEXT_PRIMARY)
                            })
                            .child(champ_name),
                    )
                    .when(!sub_label.is_empty(), |el| {
                        el.child(
                            div()
                                .mt(px(4.0))
                                .text_size(px(if small { 10.0 } else { 11.0 }))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .when(is_active, |e| e.text_color(c(0xa78bfa)))
                                .when(!is_active, |e| e.text_color(c(0xb8d7ff)))
                                .child(sub_label),
                        )
                    }),
            );

            // Edit / Set button (practice mode)
            if !is_live {
                let side_target = if is_enemy {
                    DraftPickerTarget::EnemySlot(idx)
                } else {
                    DraftPickerTarget::AllySlot(idx)
                };
                lane = lane.child(
                    div()
                        .id(SharedString::from(format!("df-lane-edit-{side_key}-{idx}")))
                        .absolute()
                        .top(px(7.0))
                        .when(is_enemy, |el| el.left(px(8.0)))
                        .when(!is_enemy, |el| el.right(px(8.0)))
                        .h(px(22.0))
                        .px(px(7.0))
                        .invisible()
                        .group_hover("draft-lane", |s| s.visible())
                        .rounded(px(6.0))
                        .bg(c_alpha(SURFACE_0, 0.82))
                        .border_1()
                        .border_color(white_a(0.16))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .text_size(px(10.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(0xe4e4e7))
                        .hover(|s| s.bg(c(SURFACE_3)).border_color(c(0xa78bfa)))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_palette(PaletteMode::DraftPick(side_target), window, cx);
                        }))
                        .child(
                            svg()
                                .path(if locked_id.is_some() {
                                    "diff/icon-pencil.svg"
                                } else {
                                    "diff/icon-plus.svg"
                                })
                                .size(px(if locked_id.is_some() { 10.0 } else { 12.0 }))
                                .text_color(c(0xe4e4e7)),
                        )
                        .child(if locked_id.is_some() { "Edit" } else { "Set" }),
                );
            }
            lanes = lanes.child(lane);
        }

        // â”€â”€ Bans strip â”€â”€
        let ban_slot = if small {
            22.0
        } else {
            (vp_w * 0.019).clamp(24.0, 34.0)
        };
        let mut bans_row = div()
            .h(px(bans_h))
            .flex_shrink_0()
            .border_t_1()
            .border_color(white_a(0.088))
            .px(px(if small { 5.0 } else { 10.0 }))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(if small {
                3.0
            } else {
                (vp_w * 0.004).clamp(4.0, 7.0)
            }))
            .child(
                div()
                    .mr(px(2.0))
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(if small { 8.0 } else { 9.0 }))
                    .text_color(c(TEXT_SECONDARY))
                    .child("BANS"),
            );
        for b_idx in 0..5 {
            let cid = bans.get(b_idx).copied();
            let champ = cid.and_then(|id| self.catalog.champions.get(&id).cloned());
            let target = if is_enemy {
                DraftPickerTarget::EnemyBan(b_idx)
            } else {
                DraftPickerTarget::AllyBan(b_idx)
            };
            let is_live_click = is_live;
            let mut slot = div()
                .id(SharedString::from(format!("df-ban-{side_key}-{b_idx}")))
                .relative()
                .w(px(ban_slot))
                .h(px(ban_slot))
                .flex_shrink_0()
                .rounded(px(if small { 4.0 } else { 6.0 }))
                .overflow_hidden()
                .bg(c(0x171821))
                .border_1()
                .border_color(white_a(0.10))
                .flex()
                .items_center()
                .justify_center()
                .when(!is_live, |el| {
                    el.cursor_pointer()
                        .hover(|s| s.border_color(c_alpha(0xfb7185, 0.55)).bg(c(0x20222f)))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if !is_live_click {
                        this.open_palette(PaletteMode::DraftPick(target), window, cx);
                    }
                }));
            if let Some(ch) = champ {
                slot = slot.child(game_icon(
                    &self.image_cache,
                    &self.rt,
                    Some(&ch.icon_url),
                    &ch.name,
                    ban_slot,
                    0.0,
                    white_a(0.10),
                    true,
                    true,
                ));
                // Red diagonal slash overlay
                slot = slot.child(
                    div()
                        .absolute()
                        .left(px(-2.0))
                        .right(px(-2.0))
                        .top(px(ban_slot / 2.0 - 1.0))
                        .h(px(2.0))
                        .bg(c(0xfb7185)),
                );
            } else if !is_live {
                slot = slot.child(
                    svg()
                        .path("diff/icon-plus.svg")
                        .size(px(12.0))
                        .text_color(c(0x52525b)),
                );
            }
            bans_row = bans_row.child(slot);
        }

        div()
            .w(px(rail_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c(SURFACE_1))
            .when(!is_enemy, |el| el.border_r_1().border_color(white_a(0.088)))
            .when(is_enemy, |el| el.border_l_1().border_color(white_a(0.088)))
            .child(header)
            .child(lanes)
            .child(bans_row)
            .into_any_element()
    }
}
