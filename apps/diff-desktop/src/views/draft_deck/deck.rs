use super::*;

impl DiffDesktopShell {
    pub fn render_draft_screen(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let vp_w = self.last_width;
        let vp_h = self.last_height;
        let root_h = (vp_h
            - 52.0
            - 48.0
            - if self.snapshot.phase == diff_types::AppPhase::ChampSelect
                || self.snapshot.phase == diff_types::AppPhase::InGame
            {
                38.0
            } else {
                0.0
            })
        .max(400.0);
        let small = vp_w <= 1250.0;
        let band_h = (root_h * 0.106).clamp(68.0, 102.0);
        let pad = if small {
            (vp_w * 0.014).clamp(14.0, 18.0)
        } else {
            (vp_w * 0.0165).clamp(14.0, 30.0)
        };
        let card_h = (root_h * 0.162).clamp(123.0, 178.0);
        let rail_w_main = (vp_w * 0.152).clamp(168.0, 266.0);
        let center_w_main = vp_w - rail_w_main * 2.0;
        let grid_gap = if small || vp_w <= 1320.0 { 6.0 } else { 10.0 };

        let view_draft: DraftState = self
            .draft_analyzed
            .clone()
            .unwrap_or_else(|| self.draft.clone());
        let has_any_locked = self.draft.allies.iter().any(|s| s.champion_id.is_some())
            || self.draft.enemies.iter().any(|s| s.champion_id.is_some());
        let base_win_prob = if has_any_locked {
            view_draft.win_probability.unwrap_or(50.0)
        } else {
            50.0
        };
        let for_ban = self.draft_phase_tab == DraftPhaseTab::Ban;

        let candidates = draft_view_candidates(
            &view_draft,
            &self.draft_tier_entries,
            &self.config.favorite_champions,
            &self.catalog,
            &self.draft_search,
            for_ban,
            self.draft_active_role,
        );

        let active_slot_idx = self
            .draft
            .allies
            .iter()
            .position(|s| s.assigned_role == Some(self.draft_active_role))
            .unwrap_or(2);
        let active_ally_slot = self.draft.allies.get(active_slot_idx).cloned();
        let enemy_lane_slot = self.draft.enemies.get(active_slot_idx).cloned();
        let enemy_lane_champ = enemy_lane_slot
            .and_then(|s| s.champion_id)
            .and_then(|cid| self.catalog.champions.get(&cid).cloned());

        let helping_ally = self.draft_active_role != self.draft_local_role;
        let quick_ally_role = self
            .draft
            .allies
            .iter()
            .find(|s| {
                s.assigned_role.is_some_and(|r| r != self.draft_local_role)
                    && s.champion_id.is_none()
            })
            .and_then(|s| s.assigned_role)
            .unwrap_or_else(|| {
                if self.draft_local_role == Role::Support {
                    Role::Mid
                } else {
                    Role::Support
                }
            });
        let displayed_ally_help_role = if helping_ally {
            self.draft_active_role
        } else {
            quick_ally_role
        };
        let local_slot_champion = self
            .draft
            .allies
            .iter()
            .find(|s| s.assigned_role == Some(self.draft_local_role) || s.is_local_player)
            .and_then(|s| s.champion_id)
            .or(self.draft.local_champion);

        let selected_card = self
            .draft_selected_champ
            .and_then(|cid| candidates.iter().find(|c| c.champion_id == cid).cloned())
            .or_else(|| candidates.first().cloned());
        let effective_selected_id = selected_card
            .as_ref()
            .map(|c| c.champion_id)
            .or(local_slot_champion)
            .unwrap_or(ChampionId(103));
        let inspected_champ_id = if for_ban {
            local_slot_champion
                .or_else(|| candidates.first().map(|c| c.champion_id))
                .unwrap_or(effective_selected_id)
        } else if active_ally_slot
            .as_ref()
            .and_then(|s| s.champion_id)
            .is_some()
            && self.draft_selected_champ.is_none()
        {
            active_ally_slot
                .as_ref()
                .and_then(|s| s.champion_id)
                .unwrap()
        } else {
            effective_selected_id
        };
        let is_already_locked_in_slot = !for_ban
            && active_ally_slot.as_ref().and_then(|s| s.champion_id) == Some(effective_selected_id);

        // Ensure the build sheet follows the inspected champion (and active role)
        let needs_build_load = match self.draft_build.as_ref() {
            Some(b) => {
                b.champion_id != inspected_champ_id
                    || (self.draft.mode == GameMode::RankedSolo
                        && b.role != Some(self.draft_active_role))
            }
            None => self.draft_selected_champ != Some(inspected_champ_id),
        };
        if needs_build_load && !self.draft_build_loading {
            self.load_draft_build(inspected_champ_id, cx);
        }

        let inspected_champ = self.catalog.champions.get(&inspected_champ_id).cloned();
        let accent = inspected_champ
            .as_ref()
            .map(|ch| champion_region_profile(Some(&ch.key), &ch.tags).accent_hex)
            .unwrap_or_else(|| if helping_ally { 0x60a5fa } else { 0xa78bfa });

        let effective_delta = if for_ban || is_already_locked_in_slot {
            0.0
        } else {
            selected_card.as_ref().map(|c| c.delta).unwrap_or(0.0)
        };
        let final_projected = (base_win_prob + effective_delta).clamp(15.0, 85.0);
        let proj_bar_left = if effective_delta >= 0.0 {
            base_win_prob
        } else {
            (base_win_prob + effective_delta).max(0.0)
        };
        let proj_bar_width = (100.0 - proj_bar_left).min(effective_delta.abs());

        let preview_champion: Option<(Role, ChampionId)> =
            if for_ban || is_already_locked_in_slot || is_already_locked_in_slot {
                None
            } else {
                Some((self.draft_active_role, effective_selected_id))
            };
        let preview_champion = if for_ban { None } else { preview_champion };

        let accent_hex = accent;
        let _phase_is_ban = for_ban;
        // Draft hero backdrop: fixed dusk/night Rift panorama (hour 20.1 / 21.2 ban / 18.8 helping)
        if self.draft_hero_rift.is_none() {
            let hour = if for_ban {
                21.2
            } else if helping_ally {
                18.8
            } else {
                20.1
            };
            self.draft_hero_rift = Some(diff_graphics::build_rift_image(
                &diff_graphics::atmosphere(hour),
            ));
        }
        let draft_hero_img = self.draft_hero_rift.clone().unwrap();

        // â”€â”€ Hero win-probability band â”€â”€
        let hero_tag: String = if for_ban {
            "Waiting for picks".into()
        } else if effective_delta != 0.0 {
            selected_card
                .as_ref()
                .and_then(|c| self.catalog.champions.get(&c.champion_id))
                .map(|c| format!("With {}", c.name))
                .unwrap_or_else(|| "Even draft".into())
        } else if is_already_locked_in_slot {
            "Locked in".into()
        } else {
            "Even draft".into()
        };
        let hero_title = if for_ban {
            "Ban phase"
        } else {
            "Win probability"
        };
        let hero_pct_font = (vp_w * 0.0115).clamp(14.0, 17.0);

        let hero = div()
            .relative()
            .h(px(band_h))
            .flex_shrink_0()
            .overflow_hidden()
            .border_b_1()
            .border_color(white_a(0.088))
            .px(px(pad))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(13.0))
            .child(
                div().absolute().inset_0().overflow_hidden().child(
                    img(draft_hero_img.clone())
                        .absolute()
                        .top(px(
                            -((center_w_main * (144.0 / 896.0) - band_h) * 0.56).max(0.0)
                        ))
                        .left(px(0.0))
                        .w(px(center_w_main))
                        .h(px(center_w_main * (144.0 / 896.0)))
                        .object_fit(gpui::ObjectFit::Fill),
                ),
            )
            // `.df-hero::before`: dark side vignette (left + right) and bottom fade
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.0,
                linear_color_stop(c_alpha(SURFACE_0, 0.87), 0.0),
                linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.42),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                270.0,
                linear_color_stop(c_alpha(SURFACE_0, 0.85), 0.0),
                linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.40),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.0,
                linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.0),
                linear_color_stop(c_alpha(SURFACE_0, 0.62), 1.0),
            )))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(if small {
                                16.0
                            } else {
                                (vp_w * 0.0125).clamp(16.0, 19.0)
                            }))
                            .text_color(c(TEXT_PRIMARY))
                            .whitespace_nowrap()
                            .child(hero_title),
                    )
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(11.0))
                            .text_color(c(0xe4e4e7))
                            .whitespace_nowrap()
                            .child(hero_tag.to_uppercase()),
                    )
                    .child(div().flex_1())
                    .when(!for_ban, |el| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(hero_pct_font))
                                .child(
                                    div()
                                        .text_color(c(TEXT_PRIMARY))
                                        .child(fmt_pct(base_win_prob)),
                                )
                                .when(effective_delta != 0.0, |e| {
                                    let col = if effective_delta > 0.0 {
                                        c(ACCENT_EMERALD)
                                    } else {
                                        c(0xfb7185)
                                    };
                                    e.child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(c(TEXT_SECONDARY))
                                            .child("â†’"),
                                    )
                                    .child(div().text_color(col).child(fmt_pct(final_projected)))
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .h(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(3.0))
                    .when(for_ban, |el| el.opacity(0.22))
                    .child(
                        div()
                            .h_full()
                            .w(relative(
                                (if for_ban { 50.0 } else { base_win_prob }.clamp(0.0, 100.0))
                                    / 100.0,
                            ))
                            .rounded(px(2.0))
                            .bg(c(0x60a5fa)),
                    )
                    .child(div().h_full().flex_1().rounded(px(2.0)).bg(c(0xfb7185)))
                    .child(
                        div()
                            .absolute()
                            .top(px(-3.5))
                            .left(relative(0.5))
                            .w(px(2.0))
                            .h(px(13.0))
                            .rounded(px(1.0))
                            .bg(c(0xffffff)),
                    )
                    .when(!for_ban && proj_bar_width > 0.05, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top_0()
                                .h(px(6.0))
                                .left(relative((proj_bar_left / 100.0).clamp(0.0, 1.0)))
                                .w(relative((proj_bar_width / 100.0).clamp(0.0, 1.0)))
                                .rounded(px(2.0))
                                .overflow_hidden()
                                .child(
                                    img(hatched_bar_image(effective_delta >= 0.0))
                                        .size_full()
                                        .object_fit(gpui::ObjectFit::Cover),
                                ),
                        )
                    }),
            );

        // â”€â”€ Scroll body â”€â”€
        let mut scroll_body = div().flex().flex_col().w_full();

        // ARAM / Mayhem bench bar
        if !self.draft.bench_champions.is_empty() {
            scroll_body = scroll_body.child(
                div()
                    .mt(px(10.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(white_a(0.088))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("BENCH"),
                    )
                    .children(self.draft.bench_champions.clone().into_iter().map(|cid| {
                        let ch = self.catalog.champions.get(&cid).cloned();
                        let active = inspected_champ_id == cid;
                        div()
                            .id(("draft-bench", cid.0))
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(if active { c(accent) } else { white_a(0.10) })
                            .bg(c(SURFACE_2))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .text_color(c(0xd4d4d8))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.draft_selected_champ = Some(cid);
                                cx.notify();
                            }))
                            .when_some(ch.as_ref(), |el, ch| {
                                el.child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    Some(&ch.icon_url),
                                    &ch.name,
                                    20.0,
                                    4.0,
                                    white_a(0.15),
                                    true,
                                    true,
                                ))
                                .child(ch.name.clone())
                            })
                    })),
            );
        }

        // â”€â”€ Control strip â”€â”€
        let role_icon_active = role_icon_path(self.draft_active_role);
        let phase_icon_tabs = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(white_a(0.088))
            .bg(c(SURFACE_1))
            .children(
                [
                    (DraftPhaseTab::Ban, "Bans"),
                    (DraftPhaseTab::Pick, "Picks"),
                    (DraftPhaseTab::Build, "Build"),
                ]
                .into_iter()
                .map(|(pt, label)| {
                    let active = if self.draft_dock_section != DraftDockSection::Top {
                        pt == DraftPhaseTab::Build
                    } else {
                        self.draft_phase_tab == pt
                    };
                    div()
                        .id(SharedString::from(format!("df-phase-{label}")))
                        .h(px(26.0))
                        .px(px(if small { 8.0 } else { 11.0 }))
                        .rounded(px(6.0))
                        .border_1()
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(if small { 11.0 } else { 12.0 }))
                        .whitespace_nowrap()
                        .when(active, |el| {
                            el.bg(c(SURFACE_3))
                                .text_color(c(0xffffff))
                                .border_color(white_a(0.14))
                        })
                        .when(!active, |el| {
                            el.border_color(gpui::hsla(0.0, 0.0, 0.0, 0.0))
                                .text_color(c(TEXT_SECONDARY))
                                .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| match pt {
                            DraftPhaseTab::Build => {
                                this.draft_phase_tab = DraftPhaseTab::Pick;
                                this.draft_dock_section = DraftDockSection::Matrix;
                                cx.notify();
                            }
                            DraftPhaseTab::Pick => {
                                this.draft_phase_tab = DraftPhaseTab::Pick;
                                this.draft_search.clear();
                                this.draft_selected_champ = None;
                                this.draft_dock_section = DraftDockSection::Top;
                                this.reanalyze_draft(cx);
                                this.load_draft_tier_list(cx);
                                cx.notify();
                            }
                            DraftPhaseTab::Ban => {
                                this.draft_phase_tab = DraftPhaseTab::Ban;
                                this.draft_search.clear();
                                this.draft_selected_champ = None;
                                this.draft_dock_section = DraftDockSection::Top;
                                this.reanalyze_draft(cx);
                                this.load_draft_tier_list(cx);
                                cx.notify();
                            }
                        }))
                        .child(label)
                }),
            );

        let mut role_target_tabs: Option<AnyElement> = None;
        if self.draft_phase_tab != DraftPhaseTab::Ban {
            let local_role = self.draft_local_role;
            let help_role = displayed_ally_help_role;
            role_target_tabs = Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .p(px(3.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(white_a(0.088))
                    .bg(c(SURFACE_1))
                    .child(
                        div()
                            .id("df-my-pick")
                            .h(px(26.0))
                            .px(px(if small { 8.0 } else { 11.0 }))
                            .rounded(px(6.0))
                            .border_1()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(if small { 11.0 } else { 12.0 }))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .when(!helping_ally, |el| {
                                el.bg(c(SURFACE_3))
                                    .text_color(c(0xffffff))
                                    .border_color(white_a(0.14))
                            })
                            .when(helping_ally, |el| {
                                el.border_color(gpui::hsla(0.0, 0.0, 0.0, 0.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.draft_active_role = local_role;
                                this.draft_phase_tab = DraftPhaseTab::Pick;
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
                            }))
                            .child(
                                svg()
                                    .path(role_icon_path(local_role))
                                    .size(px(14.0))
                                    .text_color(if !helping_ally {
                                        c(accent)
                                    } else {
                                        c(TEXT_SECONDARY)
                                    }),
                            )
                            .child("My pick"),
                    )
                    .child(
                        div()
                            .id("df-help-pick")
                            .h(px(26.0))
                            .px(px(if small { 8.0 } else { 11.0 }))
                            .rounded(px(6.0))
                            .border_1()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(if small { 11.0 } else { 12.0 }))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .when(helping_ally, |el| {
                                el.bg(c(SURFACE_3))
                                    .text_color(c(0xffffff))
                                    .border_color(white_a(0.14))
                            })
                            .when(!helping_ally, |el| {
                                el.border_color(gpui::hsla(0.0, 0.0, 0.0, 0.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.draft_active_role = help_role;
                                this.draft_phase_tab = DraftPhaseTab::Pick;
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
                            }))
                            .child(
                                svg()
                                    .path(role_icon_path(help_role))
                                    .size(px(14.0))
                                    .text_color(if helping_ally {
                                        c(accent)
                                    } else {
                                        c(TEXT_SECONDARY)
                                    }),
                            )
                            .child(format!("Help {}", role_label(help_role).to_lowercase())),
                    )
                    .into_any_element(),
            );
        }

        let control_title = if for_ban {
            "Ban suggestions".to_string()
        } else if helping_ally {
            format!(
                "Picks for {}",
                role_label(self.draft_active_role).to_lowercase()
            )
        } else {
            "Your picks".to_string()
        };
        let context_text = if for_ban {
            format!("For {}", role_label(self.draft_active_role))
        } else if let Some(enemy) = &enemy_lane_champ {
            format!("{} vs {}", role_label(self.draft_active_role), enemy.name)
        } else {
            role_label(self.draft_active_role).to_string()
        };
        let has_search = !self.draft_search.is_empty();

        let search_box = div()
            .h(px(32.0))
            .w(px(if small {
                136.0
            } else if vp_w <= 1440.0 {
                172.0
            } else {
                (vp_w * 0.145).clamp(172.0, 215.0)
            }))
            .px(px(if small { 7.0 } else { 10.0 }))
            .rounded(px(8.0))
            .border_1()
            .border_color(white_a(0.10))
            .bg(c(SURFACE_1))
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                svg()
                    .path("diff/icon-search.svg")
                    .size(px(14.0))
                    .text_color(c(TEXT_SECONDARY)),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.draft_search_input)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .h(px(if small { 23.0 } else { 25.0 })),
                ),
            )
            .when(!small, |el| {
                el.when(has_search, |e| {
                    e.child(
                        div()
                            .id("df-search-clear")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.draft_search.clear();
                                this.draft_search_input.update(cx, |s, cx| {
                                    s.set_value("", window, cx);
                                });
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-x.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            ),
                    )
                })
                .when(!has_search, |e| {
                    e.child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.0))
                            .text_color(c(TEXT_SECONDARY))
                            .px(px(4.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(white_a(0.12))
                            .child("/"),
                    )
                })
            });

        let live = self.snapshot.draft.is_some();
        let control = div()
            .min_h(px((root_h * 0.078).clamp(56.0, 74.0)))
            .py(px(8.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(if small { 6.0 } else { 8.0 }))
            .child(
                div()
                    .mr(px(2.0))
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(if small {
                        18.0
                    } else {
                        (vp_w * 0.0175).clamp(20.0, 26.0)
                    }))
                    .text_color(c(TEXT_PRIMARY))
                    .whitespace_nowrap()
                    .child(control_title),
            )
            .when(!small, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px(12.5))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(c(TEXT_SECONDARY))
                        .child(
                            svg()
                                .path(role_icon_active)
                                .size(px(16.0))
                                .text_color(c(TEXT_SECONDARY)),
                        )
                        .child(context_text),
                )
            })
            .child(search_box)
            .child(div().flex_1())
            .child(phase_icon_tabs)
            .when_some(role_target_tabs, |el, tabs| el.child(tabs))
            .when(!live, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id("df-practice-sample")
                                .flex_shrink_0()
                                .w(px(32.0))
                                .h(px(32.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(white_a(0.10))
                                .bg(c(SURFACE_1))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.18)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.draft = create_sample_draft(&this.catalog);
                                    this.draft_local_role = Role::Mid;
                                    this.draft_active_role = Role::Mid;
                                    this.draft_phase_tab = DraftPhaseTab::Pick;
                                    this.draft_selected_champ = None;
                                    this.draft_build = None;
                                    this.reanalyze_draft(cx);
                                    this.load_draft_tier_list(cx);
                                    this.show_toast("Loaded sample practice draft", cx);
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("diff/icon-sparkles.svg")
                                        .size(px(14.0))
                                        .text_color(c(accent)),
                                ),
                        )
                        .child(
                            div()
                                .id("df-practice-clear")
                                .flex_shrink_0()
                                .w(px(32.0))
                                .h(px(32.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(white_a(0.10))
                                .bg(c(SURFACE_1))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.18)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.draft = create_empty_draft(this.draft.mode);
                                    this.draft_selected_champ = None;
                                    this.draft_build = None;
                                    this.reanalyze_draft(cx);
                                    this.load_draft_tier_list(cx);
                                    this.show_toast("Draft board cleared", cx);
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path(if has_any_locked {
                                            "diff/icon-trash.svg"
                                        } else {
                                            "diff/icon-rotate.svg"
                                        })
                                        .size(px(14.0))
                                        .text_color(c(TEXT_PRIMARY)),
                                ),
                        ),
                )
            });

        // â”€â”€ Suggestion cards grid â”€â”€
        let cards: AnyElement = if candidates.is_empty() {
            div()
                .rounded(px(12.0))
                .border_1()
                .border_color(white_a(0.08))
                .bg(c(SURFACE_1))
                .py(px(40.0))
                .flex()
                .justify_center()
                .text_size(px(12.0))
                .text_color(c(TEXT_SECONDARY))
                .child(format!(
                    "No matching suggestions for â€ś{}â€ť.",
                    self.draft_search
                ))
                .into_any_element()
        } else {
            div()
                .grid()
                .grid_cols(6)
                .gap(px(grid_gap))
                .children(candidates.iter().enumerate().map(|(idx, card)| {
                    let champ = self.catalog.champions.get(&card.champion_id).cloned();
                    let is_selected = card.champion_id == effective_selected_id;
                    let is_ban_mode = for_ban;
                    let delta = card.delta;
                    let champ_key = champ.as_ref().map(|c| c.key.clone()).unwrap_or_default();
                    let img_uri = loading_url(&champ_key);
                    let arrow_idx = idx;
                    let cid = card.champion_id;
                    let is_pool = card.in_pool;

                    let card_img: AnyElement = match self
                        .image_cache
                        .get_or_request_draft_card(&img_uri, &self.rt)
                    {
                        ImageLookup::Ready(ri) => img(ri)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(gpui::ObjectFit::Cover)
                            .into_any_element(),
                        _ => div()
                            .absolute()
                            .inset_0()
                            .bg(c(SURFACE_2))
                            .into_any_element(),
                    };
                    let tier_col = c(tier_hex(card.tier));
                    let (tier_main, tier_sup): (&str, Option<&str>) = match card.tier {
                        diff_types::Tier::SPlus => ("S", Some("+")),
                        other => (crate::data::tier_label(other), None),
                    };
                    let delta_col = if is_ban_mode || delta < 0.0 {
                        c(0xfb7185)
                    } else {
                        c(ACCENT_EMERALD)
                    };
                    let delta_text = if is_ban_mode {
                        fmt_pct(delta)
                    } else {
                        fmt_delta(delta)
                    };
                    let _ = arrow_idx;

                    div()
                        .id(("df-card", idx))
                        .relative()
                        .h(px(card_h))
                        .min_w(px(0.0))
                        .rounded(px(12.0))
                        .overflow_hidden()
                        .bg(c(SURFACE_1))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.draft_selected_champ = Some(cid);
                            this.draft_suggested_ally_role = None;
                            cx.notify();
                        }))
                        .child(card_img)
                        // `.df-tier-mark` (clean crisp tier badge over baked card vignette)
                        .child(
                            div()
                                .absolute()
                                .top(px(6.0))
                                .left(px(9.0))
                                .font_family(FONT_DISPLAY)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(if vp_w <= 1320.0 { 18.0 } else { 20.0 }))
                                .line_height(px(20.0))
                                .text_color(tier_col)
                                .flex()
                                .items_start()
                                .gap(px(1.0))
                                .child(tier_main)
                                .when_some(tier_sup, |el, sup| {
                                    el.child(
                                        div()
                                            .text_size(px(if vp_w <= 1320.0 { 13.0 } else { 14.5 }))
                                            .line_height(px(14.5))
                                            .child(sup),
                                    )
                                }),
                        )
                        .when(is_selected, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(px(12.0))
                                    .border_2()
                                    .border_color(c(accent)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(8.0))
                                    .right(px(8.0))
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .rounded_full()
                                    .bg(c(accent))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        svg()
                                            .path("diff/icon-check.svg")
                                            .size(px(11.0))
                                            .text_color(c(SURFACE_0)),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .absolute()
                                .left(px(if vp_w <= 1320.0 { 7.0 } else { 10.0 }))
                                .right(px(if vp_w <= 1320.0 { 7.0 } else { 10.0 }))
                                .bottom(px(if vp_w <= 1320.0 { 8.0 } else { 10.0 }))
                                .flex()
                                .items_end()
                                .justify_between()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .when(is_pool, |el| {
                                            el.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .rounded_full()
                                                    .bg(c(ACCENT_GOLD)),
                                            )
                                        })
                                        .child(
                                            div()
                                                .min_w(px(0.0))
                                                .truncate()
                                                .font_family(FONT_DISPLAY)
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_size(px(if vp_w <= 1320.0 {
                                                    13.5
                                                } else if vp_w <= 1480.0 {
                                                    14.5
                                                } else {
                                                    16.0
                                                }))
                                                .text_color(c(0xffffff))
                                                .child(
                                                    champ
                                                        .as_ref()
                                                        .map(|c| c.name.clone())
                                                        .unwrap_or_else(|| {
                                                            format!("#{}", card.champion_id.0)
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_size(px(if vp_w <= 1320.0 { 11.0 } else { 12.5 }))
                                        .text_color(delta_col)
                                        .child(delta_text),
                                ),
                        )
                }))
                .into_any_element()
        };

        // â”€â”€ Lead / CTA strip â”€â”€
        let lead_el: Option<AnyElement> = match (
            &selected_card,
            &selected_champ_info(&self.catalog, selected_card.as_ref().map(|c| c.champion_id)),
        ) {
            (Some(card), Some(champ)) => {
                let cid = card.champion_id;
                let cname = champ.name.clone();
                let active_slot = active_slot_idx;
                let phase = self.draft_phase_tab;
                let helping = helping_ally;
                let already_locked = is_already_locked_in_slot;
                let suggested = self.draft_suggested_ally_role == Some(self.draft_active_role);
                let live_click = live;
                let active_role = self.draft_active_role;
                let cta_label = if phase == DraftPhaseTab::Ban {
                    format!("Ban {cname}")
                } else if helping {
                    if suggested {
                        "Suggested".to_string()
                    } else if live_click {
                        format!("Suggest {cname}")
                    } else {
                        format!("Assign {cname}")
                    }
                } else if already_locked {
                    "View setup â†“".to_string()
                } else {
                    format!("Lock in {cname}")
                };
                Some(
                    div()
                        .min_h(px(66.0))
                        .py(px(10.0))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .text_size(px(13.0))
                                .line_height(px(19.0))
                                .text_color(c(0xc3c4cf))
                                .flex()
                                .flex_wrap()
                                .child(
                                    div()
                                        .mr(px(8.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(c(accent))
                                        .child(cname.clone()),
                                )
                                .child(card.reason.clone()),
                        )
                        .child(
                            div()
                                .id("df-lead-items")
                                .h(px(34.0))
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .px(px(13.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(white_a(0.12))
                                .bg(c(SURFACE_2))
                                .cursor_pointer()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(0xe4e4e7))
                                .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.20)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.draft_dock_section = DraftDockSection::Matrix;
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("diff/icon-box.svg")
                                        .size(px(14.0))
                                        .text_color(c(0xe4e4e7)),
                                )
                                .child("Items â†“"),
                        )
                        .child(
                            div()
                                .id("df-lead-cta")
                                .relative()
                                .h(px(34.0))
                                .overflow_hidden()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(7.0))
                                .px(px(16.0))
                                .rounded(px(8.0))
                                .bg(c(0xf4f4f6))
                                .cursor_pointer()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(12.5))
                                .text_color(c(SURFACE_0))
                                .whitespace_nowrap()
                                .hover(|s| s.bg(c(0xffffff)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if phase == DraftPhaseTab::Ban {
                                        if !live_click {
                                            let list = &mut this.draft.ally_bans;
                                            if !list.contains(&cid) && list.len() < 5 {
                                                list.push(cid);
                                            }
                                        }
                                        this.draft_phase_tab = DraftPhaseTab::Pick;
                                        this.draft_selected_champ = None;
                                        this.reanalyze_draft(cx);
                                        this.load_draft_tier_list(cx);
                                        this.show_toast(format!("Banned {cname}"), cx);
                                        cx.notify();
                                        return;
                                    }
                                    if helping {
                                        if !live_click {
                                            if let Some(slot) =
                                                this.draft.allies.get_mut(active_slot)
                                            {
                                                slot.champion_id = Some(cid);
                                                slot.completed = true;
                                            }
                                            this.draft_suggested_ally_role = None;
                                            this.reanalyze_draft(cx);
                                            this.load_draft_tier_list(cx);
                                            this.show_toast(
                                                format!(
                                                    "Assigned {cname} to {}",
                                                    role_label(active_role)
                                                ),
                                                cx,
                                            );
                                        } else {
                                            this.draft_suggested_ally_role = Some(active_role);
                                            this.show_toast(
                                                format!(
                                                    "Suggested {cname} for {}",
                                                    role_label(active_role)
                                                ),
                                                cx,
                                            );
                                        }
                                        cx.notify();
                                        return;
                                    }
                                    if already_locked {
                                        this.draft_dock_section = DraftDockSection::Sheet;
                                        cx.notify();
                                        return;
                                    }
                                    if !live_click {
                                        if let Some(slot) = this.draft.allies.get_mut(active_slot) {
                                            slot.champion_id = Some(cid);
                                            slot.completed = true;
                                            slot.is_local_player = true;
                                        }
                                        this.draft.local_champion = Some(cid);
                                        this.draft_ally_damage_preview = None;
                                        this.reanalyze_draft(cx);
                                        this.load_draft_tier_list(cx);
                                        this.show_toast(
                                            format!(
                                                "Locked in {cname} ({})",
                                                role_label(active_role)
                                            ),
                                            cx,
                                        );
                                    }
                                    this.draft_dock_section = DraftDockSection::Sheet;
                                    cx.notify();
                                }))
                                .child(cta_label),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        };

        scroll_body = scroll_body
            .child(control)
            .child(cards)
            .when_some(lead_el, |el, lead| el.child(lead))
            .child(dither_rule(0.0))
            .child(self.render_draft_build_sheet(vp_w, root_h, inspected_champ_id, accent_hex, cx));

        let scroll = div()
            .id("draft-scroll-region")
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_y_scroll()
            .track_scroll(&self.draft_scroll)
            .pl(px(pad))
            .pr(px((pad - 4.0).max(0.0)))
            .pb(px(28.0))
            .child(scroll_body);

        let center = div()
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .child(hero)
            .child(scroll)
            .child(Scrollbar::vertical(&self.draft_scroll));

        let left_rail =
            self.render_draft_rail(false, vp_w, root_h, preview_champion, base_win_prob, cx);
        let right_rail = self.render_draft_rail(
            true,
            vp_w,
            root_h,
            None,
            (100.0 - base_win_prob).max(0.0),
            cx,
        );

        let _ = (mode_label, DraftRuneTab::All, self.catalog.items.len(), pad);

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .flex()
            .items_stretch()
            .child(left_rail)
            .child(center)
            .child(right_rail)
            .into_any_element()
    }
}
