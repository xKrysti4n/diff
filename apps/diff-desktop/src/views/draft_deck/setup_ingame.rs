//! Setup phase (reusing Patyna Builds Overview & Items), In-Game tactical plan,
//! and the bottom Draft action strip.

use super::*;
use crate::models::compute_skill_priority;

impl DiffDesktopShell {
    pub(super) fn df_render_setup_body(
        &self,
        state: &DraftRenderState,
        compact: bool,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(build) = self.draft_build.as_ref() else {
            return div()
                .py(px(56.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child(if self.draft_build_loading {
                    "Loading build setup…"
                } else {
                    "Select a champion in Picks to configure runes, spells and items."
                })
                .into_any_element();
        };

        let champ = self.catalog.champions.get(&build.champion_id);
        let champ_key = champ.map(|c| c.key.as_str());
        let choices = build_choices(build);
        let selected_idx = if self.champ_selected_core_idx < choices.len() {
            self.champ_selected_core_idx
        } else {
            0
        };
        let active_tab = self.draft_setup_tab;

        let sub_tabs = div()
            .px(px(18.0))
            .py(px(6.0))
            .bg(c(PATYNA_COAL))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(px(16.0))
            .children(
                [
                    (DraftSetupTab::Overview, "Overview"),
                    (DraftSetupTab::Items, "Items"),
                ]
                .into_iter()
                .map(|(tab, label)| {
                    let active = active_tab == tab;
                    div()
                        .id(SharedString::from(format!("df-setup-tab-{label}")))
                        .relative()
                        .py(px(7.0))
                        .px(px(4.0))
                        .cursor_pointer()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(12.5))
                        .text_color(if active {
                            c(PATYNA_ACCENT)
                        } else {
                            c(PATYNA_TEXT_SECONDARY)
                        })
                        .hover(|s| s.text_color(c(PATYNA_TEXT_PRIMARY)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.draft_setup_tab = tab;
                            cx.notify();
                        }))
                        .child(label)
                        .when(active, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(2.0))
                                    .bg(c(PATYNA_ACCENT)),
                            )
                        })
                }),
            )
            .child(div().flex_1())
            .when_some(state.enemy_lane_champ.as_ref(), |el, enemy| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .font_family(FONT_SANS)
                        .text_size(px(12.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child("vs")
                        .child(game_icon(
                            &self.image_cache,
                            &self.rt,
                            Some(&enemy.icon_url),
                            &enemy.name,
                            24.0,
                            5.0,
                            white_a(0.14),
                            true,
                            true,
                        ))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                .child(enemy.name.clone()),
                        ),
                )
            });

        let content = match active_tab {
            DraftSetupTab::Overview => self.bv_render_overview(
                OverviewRenderCtx {
                    build,
                    choices: &choices,
                    selected_idx,
                    champ_key,
                    compact,
                    wide,
                    comparing: false,
                },
                cx,
            ),
            DraftSetupTab::Items => self.bv_render_items_tab(build, compact, wide, cx),
        };

        div()
            .w_full()
            .flex()
            .flex_col()
            .child(sub_tabs)
            .child(content)
            .into_any_element()
    }

    pub(super) fn df_render_ingame_body(
        &self,
        state: &DraftRenderState,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let champ = self.catalog.champions.get(&state.local_champ_id).cloned();
        let champ_name = champ
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("Champion #{}", state.local_champ_id.0));
        let hero_splash = champ.as_ref().and_then(|ch| {
            let url = splash_url(&ch.key);
            match self.image_cache.get_or_request_uncropped(&url, &self.rt) {
                ImageLookup::Ready(im) => Some(im),
                _ => None,
            }
        });

        let matchup_kicker = match &state.enemy_lane_champ {
            Some(enemy) => format!(
                "MATCHUP  /  {} VS {}",
                role_label(self.draft_local_role).to_uppercase(),
                enemy.name.to_uppercase()
            ),
            None => format!(
                "MATCHUP  /  {}",
                role_label(self.draft_local_role).to_uppercase()
            ),
        };

        let lane_plan = state
            .view_draft
            .recommendations
            .iter()
            .find(|r| r.champion_id == state.local_champ_id && !r.reasons.is_empty())
            .map(|r| r.reasons.join(" · "))
            .unwrap_or_else(|| {
                if let Some(enemy) = &state.enemy_lane_champ {
                    format!(
                        "Track {} cooldowns before committing trades. Play around your jungler's engage and objective timers.",
                        enemy.name
                    )
                } else {
                    "Play around your power spikes, keep vision control near river objectives, and sync cooldowns with your frontline.".to_string()
                }
            });

        // Hero matchup banner
        let hero = div()
            .relative()
            .w_full()
            .min_h(px(150.0))
            .overflow_hidden()
            .bg(c(PATYNA_RAISED))
            .border_b_1()
            .border_color(patyna_border())
            .px(px(22.0))
            .py(px(18.0))
            .flex()
            .flex_col()
            .justify_end()
            .when_some(hero_splash, |el, im| {
                el.child(
                    img(im)
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
            })
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.0,
                linear_color_stop(c_alpha(PATYNA_COAL, 0.96), 0.18),
                linear_color_stop(c_alpha(PATYNA_COAL, 0.28), 0.85),
            )))
            .child(
                div()
                    .relative()
                    .max_w(px(620.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(10.5))
                            .text_color(c(PATYNA_ACCENT))
                            .child(matchup_kicker),
                    )
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(28.0))
                            .line_height(px(30.0))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(champ_name),
                    )
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .text_size(px(13.0))
                            .line_height(px(19.0))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child(lane_plan),
                    ),
            );

        // Customized Runes & Spells + Build Path from Setup
        let (runes_card, build_card) = if let Some(build) = self.draft_build.as_ref() {
            let perks = self
                .champ_custom_perks
                .as_deref()
                .unwrap_or(&build.runes.selected_perk_ids);
            let keystone = perks.first().and_then(|id| self.catalog.runes.get(id));
            let primary_names: Vec<String> = perks
                .iter()
                .take(4)
                .filter_map(|id| self.catalog.runes.get(id).map(|r| r.name.clone()))
                .collect();
            let sub_names: Vec<String> = perks
                .iter()
                .skip(4)
                .take(2)
                .filter_map(|id| self.catalog.runes.get(id).map(|r| r.name.clone()))
                .collect();

            let spell_opts = spell_pair_options(build);
            let sp_idx = if self.champ_selected_spell_idx < spell_opts.len() {
                self.champ_selected_spell_idx
            } else {
                0
            };
            let sp_pair = ordered_spell_pair(
                spell_opts
                    .get(sp_idx)
                    .map(|s| s.spells)
                    .unwrap_or(build.summoner_spells),
                self.champ_swap_spells_df,
            );

            let choices = build_choices(build);
            let sel_idx = if self.champ_selected_core_idx < choices.len() {
                self.champ_selected_core_idx
            } else {
                0
            };
            let eff_slots =
                effective_six_slots(build, choices.get(sel_idx), &self.champ_custom_route);
            let base_slots = default_six_slots(build, choices.get(sel_idx));
            let items: Vec<diff_types::ItemId> = eff_slots
                .iter()
                .enumerate()
                .filter_map(|(i, slot)| (*slot).or(base_slots[i]))
                .collect();
            let skill_prio = compute_skill_priority(&build.skill_order);
            let skill_str = skill_prio
                .iter()
                .map(|k| format!("{k:?}"))
                .collect::<Vec<_>>()
                .join(" → ");

            let r_card = div()
                .flex_1()
                .min_w_0()
                .p(px(18.0))
                .when(!compact, |el| el.border_r_1().border_color(patyna_border()))
                .when(compact, |el| el.border_b_1().border_color(patyna_border()))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_size(px(10.0))
                        .text_color(c(PATYNA_TEXT_MUTED))
                        .child("RUNES & SUMMONER SPELLS"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(10.0))
                        .when_some(keystone, |el, ks| {
                            el.child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&ks.icon_url),
                                &ks.name,
                                36.0,
                                18.0,
                                c(PATYNA_ACCENT),
                                false,
                                true,
                            ))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(15.0))
                                    .text_color(c(PATYNA_TEXT_PRIMARY))
                                    .child(ks.name.clone()),
                            )
                        })
                        .child(div().w(px(8.0)))
                        .children(sp_pair.into_iter().filter_map(|sid| {
                            let sp = self.catalog.summoner_spells.get(&sid)?;
                            Some(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&sp.icon_url),
                                &sp.name,
                                30.0,
                                5.0,
                                white_a(0.14),
                                true,
                                true,
                            ))
                        })),
                )
                .when(!primary_names.is_empty(), |el| {
                    el.child(
                        div()
                            .font_family(FONT_SANS)
                            .text_size(px(12.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(primary_names.join(" · ")),
                    )
                })
                .when(!sub_names.is_empty(), |el| {
                    el.child(
                        div()
                            .font_family(FONT_SANS)
                            .text_size(px(12.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(sub_names.join(" · ")),
                    )
                })
                .into_any_element();

            let b_card = div()
                .flex_1()
                .min_w_0()
                .p(px(18.0))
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
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(10.0))
                                .text_color(c(PATYNA_TEXT_MUTED))
                                .child("BUILD PATH"),
                        )
                        .when(!skill_str.is_empty(), |el| {
                            el.child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(11.0))
                                    .text_color(c(PATYNA_ACCENT))
                                    .child(skill_str),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .children(items.iter().enumerate().map(|(i, &id)| {
                            let info = self.catalog.items.get(&id);
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .when(i > 0, |e| {
                                    e.child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(c(PATYNA_TEXT_MUTED))
                                            .child("›"),
                                    )
                                })
                                .child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    info.map(|x| x.icon_url.as_str()),
                                    &info
                                        .map(|x| x.name.clone())
                                        .unwrap_or_else(|| format!("#{}", id.0)),
                                    34.0,
                                    5.0,
                                    white_a(0.14),
                                    true,
                                    true,
                                ))
                        })),
                )
                .child(
                    div()
                        .font_family(FONT_SANS)
                        .text_size(px(12.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(
                            items
                                .iter()
                                .filter_map(|id| {
                                    self.catalog.items.get(id).map(|x| x.name.as_str())
                                })
                                .collect::<Vec<_>>()
                                .join(" → "),
                        ),
                )
                .into_any_element();

            (r_card, b_card)
        } else {
            (
                div()
                    .flex_1()
                    .p(px(18.0))
                    .text_size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child("Build data loading…")
                    .into_any_element(),
                div().flex_1().into_any_element(),
            )
        };

        // Teamfight & Damage Composition strip
        let dmg_section = state.view_draft.ally_damage.as_ref().map(|d| {
            div()
                .w_full()
                .px(px(18.0))
                .py(px(14.0))
                .border_t_1()
                .border_color(patyna_border())
                .bg(c(PATYNA_RAISED))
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
                                .font_family(FONT_MONO)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(10.0))
                                .text_color(c(PATYNA_TEXT_MUTED))
                                .child("TEAM DAMAGE PROFILE"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .font_family(FONT_MONO)
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .text_color(c(PATYNA_GOLD_TEXT))
                                        .child(format!("AD {:.0}%", d.physical_pct)),
                                )
                                .child(
                                    div()
                                        .text_color(c(BLUE_TEAM_HEX))
                                        .child(format!("AP {:.0}%", d.magic_pct)),
                                )
                                .child(
                                    div()
                                        .text_color(c(PATYNA_TEXT_PRIMARY))
                                        .child(format!("True {:.0}%", d.true_pct)),
                                ),
                        ),
                )
                .child(
                    div()
                        .h(px(6.0))
                        .w_full()
                        .rounded(px(3.0))
                        .overflow_hidden()
                        .bg(c(PATYNA_HOVER))
                        .flex()
                        .child(
                            div()
                                .h_full()
                                .w(relative((d.physical_pct / 100.0).clamp(0.0, 1.0)))
                                .bg(c(PATYNA_GOLD_TEXT)),
                        )
                        .child(
                            div()
                                .h_full()
                                .w(relative((d.magic_pct / 100.0).clamp(0.0, 1.0)))
                                .bg(c(BLUE_TEAM_HEX)),
                        )
                        .child(
                            div()
                                .h_full()
                                .w(relative((d.true_pct / 100.0).clamp(0.0, 1.0)))
                                .bg(c(PATYNA_TEXT_PRIMARY)),
                        ),
                )
        });

        let _ = cx;
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(hero)
            .child(
                div()
                    .w_full()
                    .flex()
                    .when(compact, |el| el.flex_col())
                    .child(runes_card)
                    .child(build_card),
            )
            .when_some(dmg_section, |el, s| el.child(s))
            .into_any_element()
    }

    pub(super) fn df_render_action_bar(
        &self,
        state: &DraftRenderState,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let local_role = self.draft_local_role;
        let is_live = state.is_live;

        // When helping an ally, show simple return bar
        if state.helping_ally {
            let role_name = role_label(self.draft_active_role);
            let sel_name = state
                .selected_candidate
                .as_ref()
                .and_then(|c| self.catalog.champions.get(&c.champion_id))
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Champion".to_string());
            let back_lbl = if self.draft_phase_tab == DraftPhaseTab::Build {
                "← Back to my build"
            } else {
                "← Back to my pick"
            };
            return div()
                .min_h(px(56.0))
                .px(px(18.0))
                .py(px(10.0))
                .bg(c(PATYNA_RAISED))
                .border_t_1()
                .border_color(patyna_border())
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .font_family(FONT_SANS)
                        .text_size(px(12.5))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(format!("Previewing {sel_name} for {role_name}")),
                )
                .child(
                    div()
                        .id("df-action-back-mine")
                        .h(px(34.0))
                        .px(px(14.0))
                        .rounded(px(6.0))
                        .bg(c(PATYNA_ACCENT))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(12.5))
                        .text_color(c(PATYNA_COAL))
                        .hover(|s| s.opacity(0.90))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.draft_active_role = local_role;
                            this.draft_ally_selected_champ = None;
                            this.draft_pool_only = false;
                            this.draft_search.clear();
                            this.draft_search_input
                                .update(cx, |s, cx| s.set_value("", window, cx));
                            this.reanalyze_draft(cx);
                            this.load_draft_tier_list(cx);
                            cx.notify();
                        }))
                        .child(back_lbl),
                )
                .into_any_element();
        }

        let left_content: AnyElement = match state.effective_phase {
            DraftPhaseTab::Ban => {
                let ban_name = state
                    .selected_candidate
                    .as_ref()
                    .and_then(|c| self.catalog.champions.get(&c.champion_id))
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "None".to_string());
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .font_family(FONT_SANS)
                    .text_size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child("Ban preview")
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(PATYNA_ACCENT))
                            .child(ban_name),
                    )
                    .into_any_element()
            }
            DraftPhaseTab::Pick => {
                let quick_icons = self.draft_build.as_ref().map(|b| {
                    let ks = b
                        .runes
                        .selected_perk_ids
                        .first()
                        .and_then(|id| self.catalog.runes.get(id));
                    let sp_pair = ordered_spell_pair(b.summoner_spells, self.champ_swap_spells_df);
                    let core: Vec<diff_types::ItemId> =
                        b.items.core.iter().take(3).copied().collect();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when_some(ks, |el, r| {
                            el.child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&r.icon_url),
                                &r.name,
                                26.0,
                                13.0,
                                c(PATYNA_ACCENT),
                                false,
                                true,
                            ))
                        })
                        .children(sp_pair.into_iter().filter_map(|sid| {
                            let sp = self.catalog.summoner_spells.get(&sid)?;
                            Some(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&sp.icon_url),
                                &sp.name,
                                24.0,
                                4.0,
                                white_a(0.14),
                                true,
                                true,
                            ))
                        }))
                        .when(!compact, |el| {
                            el.child(div().w(px(6.0)))
                                .children(core.into_iter().map(|id| {
                                    let info = self.catalog.items.get(&id);
                                    game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        info.map(|x| x.icon_url.as_str()),
                                        &info
                                            .map(|x| x.name.clone())
                                            .unwrap_or_else(|| format!("#{}", id.0)),
                                        26.0,
                                        4.0,
                                        white_a(0.14),
                                        true,
                                        true,
                                    )
                                }))
                        })
                });
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(14.0))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child("Quick setup"),
                    )
                    .when_some(quick_icons, |el, q| el.child(q))
                    .into_any_element()
            }
            DraftPhaseTab::Build => {
                let is_custom = self.champ_custom_perks.is_some()
                    || self.champ_custom_route.iter().any(Option::is_some)
                    || self.champ_swap_spells_df;
                let synced = self.draft_sheet_synced;
                let syncing = self.draft_sheet_syncing;
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(if is_custom { "CUSTOM SETUP" } else { "PRESET" }),
                    )
                    .child(
                        div()
                            .id("df-sync-setup-btn")
                            .h(px(34.0))
                            .px(px(14.0))
                            .rounded(px(6.0))
                            .bg(c(PATYNA_IMPORT_BG))
                            .border_1()
                            .border_color(c_alpha(PATYNA_ACCENT, 0.42))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(12.5))
                            .text_color(c(PATYNA_ACCENT))
                            .when(syncing, |el| el.opacity(0.6))
                            .hover(|s| s.bg(c(PATYNA_HOVER)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sync_draft_setup(cx);
                            }))
                            .child(if syncing {
                                "Syncing…"
                            } else if synced {
                                "✓ Synced to client"
                            } else {
                                "Sync runes & spells"
                            }),
                    )
                    .into_any_element()
            }
            DraftPhaseTab::InGame => {
                let skill_text = self
                    .draft_build
                    .as_ref()
                    .map(|b| {
                        compute_skill_priority(&b.skill_order)
                            .iter()
                            .map(|k| format!("{k:?}"))
                            .collect::<Vec<_>>()
                            .join(" → ")
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Q → W → E".to_string());
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .font_family(FONT_SANS)
                    .text_size(px(12.5))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child("Skill priority")
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(c(PATYNA_ACCENT))
                            .child(skill_text),
                    )
                    .into_any_element()
            }
        };

        // Bans strip in Picks (when desktop)
        let bans_strip = if state.effective_phase == DraftPhaseTab::Pick && !compact {
            let ally_bans = &self.draft.ally_bans;
            let enemy_bans = &self.draft.enemy_bans;
            if !ally_bans.is_empty() || !enemy_bans.is_empty() {
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(9.5))
                                .text_color(c(PATYNA_TEXT_MUTED))
                                .child("BANS"),
                        )
                        .children(ally_bans.iter().take(5).filter_map(|cid| {
                            let ch = self.catalog.champions.get(cid)?;
                            Some(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&ch.icon_url),
                                &ch.name,
                                22.0,
                                4.0,
                                white_a(0.14),
                                true,
                                true,
                            ))
                        }))
                        .children(enemy_bans.iter().take(5).filter_map(|cid| {
                            let ch = self.catalog.champions.get(cid)?;
                            Some(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&ch.icon_url),
                                &ch.name,
                                22.0,
                                4.0,
                                c_alpha(RED_TEAM_HEX, 0.45),
                                true,
                                true,
                            ))
                        })),
                )
            } else {
                None
            }
        } else {
            None
        };

        let next_label = match state.effective_phase {
            DraftPhaseTab::Ban => "Ban & continue →",
            DraftPhaseTab::Pick => "Prepare build →",
            DraftPhaseTab::Build => "Start game →",
            DraftPhaseTab::InGame => "Edit setup ←",
        };
        let phase_now = state.effective_phase;
        let sel_ban_id = state.selected_candidate.as_ref().map(|c| c.champion_id);
        let sel_pick_id = state.local_champ_id;

        div()
            .min_h(px(58.0))
            .px(px(18.0))
            .py(px(10.0))
            .bg(c(PATYNA_RAISED))
            .border_t_1()
            .border_color(patyna_border())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .child(left_content)
            .child(div().flex_1())
            .when_some(bans_strip, |el, b| el.child(b))
            .child(
                div()
                    .id("df-action-next")
                    .h(px(34.0))
                    .px(px(15.0))
                    .rounded(px(6.0))
                    .bg(c(PATYNA_ACCENT))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(12.5))
                    .text_color(c(PATYNA_COAL))
                    .hover(|s| s.opacity(0.90))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match phase_now {
                            DraftPhaseTab::Ban => {
                                if !is_live
                                    && let Some(bid) = sel_ban_id
                                    && !this.draft.ally_bans.contains(&bid)
                                {
                                    if this.draft.ally_bans.len() < 5 {
                                        this.draft.ally_bans.push(bid);
                                    } else {
                                        this.draft.ally_bans[0] = bid;
                                    }
                                    this.reanalyze_draft(cx);
                                }
                                this.draft_phase_tab = DraftPhaseTab::Pick;
                                this.load_draft_tier_list(cx);
                            }
                            DraftPhaseTab::Pick => {
                                if !is_live
                                    && let Some(slot) = this.draft.allies.iter_mut().find(|s| {
                                        s.assigned_role == Some(local_role) || s.is_local_player
                                    })
                                {
                                    slot.champion_id = Some(sel_pick_id);
                                    slot.completed = true;
                                    this.reanalyze_draft(cx);
                                }
                                this.draft_phase_tab = DraftPhaseTab::Build;
                            }
                            DraftPhaseTab::Build => {
                                this.draft_phase_tab = DraftPhaseTab::InGame;
                            }
                            DraftPhaseTab::InGame => {
                                this.draft_phase_tab = DraftPhaseTab::Build;
                            }
                        }
                        cx.notify();
                    }))
                    .child(next_label),
            )
            .into_any_element()
    }
}
