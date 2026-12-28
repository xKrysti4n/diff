//! Stage 2.2 — Draft View (`DraftView.tsx` + `DraftTeamRail.tsx` + `DraftBuildSheet.tsx`).
//! Includes Ally & Enemy team rails with slots & bans, Win Probability & Damage Profile bar,
//! DraftEngine Pick/Ban analysis, inline Build panel, and live LCU/fixture/practice sync.

use diff_types::{AugmentRarity, ChampionId, DraftSlot, DraftState, Role};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, ACCENT_SKY, FONT_DISPLAY, FONT_MONO, FONT_SANS,
    SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, border_high, border_line, border_seam, c, c_alpha, delta_tone,
    game_icon, rune_style_hex, rune_style_name, tier_hex, tooltip_card, white_a, wr_tone,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, SharedString, div, px, svg};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;

use crate::data::{
    ROLES_FIVE, fmt_delta, fmt_pct, mode_label, role_display, role_icon_path, tier_label,
};
use crate::models::{
    DraftPhaseTab, DraftPickerTarget, PaletteMode, build_draft_candidates, create_empty_draft,
    create_sample_draft,
};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    fn render_team_rail(
        &self,
        title: &'static str,
        is_ally: bool,
        slots: &[DraftSlot],
        bans: &[ChampionId],
        active_role: Role,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let side_accent = if is_ally { ACCENT_SKY } else { ACCENT_RED };
        let side_key = if is_ally { "ally" } else { "enemy" };

        div()
            .w(px(236.0))
            .flex_shrink_0()
            .h_full()
            .bg(c(SURFACE_1))
            .when(is_ally, |el| el.border_r_1().border_color(border_line()))
            .when(!is_ally, |el| el.border_l_1().border_color(border_line()))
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
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(c(side_accent)))
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(title),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .text_color(c(TEXT_DIM))
                            .child(format!(
                                "{}/{}",
                                slots.iter().filter(|s| s.champion_id.is_some()).count(),
                                slots.len()
                            )),
                    ),
            )
            // 5 Champion Slots
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .children(slots.iter().enumerate().map(|(idx, slot)| {
                        let role = slot.assigned_role;
                        let is_focus = is_ally && role == Some(active_role);
                        let target = if is_ally {
                            DraftPickerTarget::AllySlot(idx)
                        } else {
                            DraftPickerTarget::EnemySlot(idx)
                        };
                        let cid = slot.champion_id;
                        let cname = cid.map(|id| self.catalog.champion_name(id));
                        let icon_url = cid.and_then(|id| self.catalog.champion_icon(id));

                        div()
                            .id(SharedString::from(format!("draft-{side_key}-slot-{idx}")))
                            .h(px(56.0))
                            .px(px(10.0))
                            .rounded(px(9.0))
                            .cursor_pointer()
                            .border_1()
                            .when(is_focus, |el| {
                                el.bg(c_alpha(ACCENT_GOLD, 0.08))
                                    .border_color(c_alpha(ACCENT_GOLD, 0.48))
                            })
                            .when(!is_focus, |el| {
                                el.bg(c(SURFACE_2))
                                    .border_color(border_seam())
                                    .hover(|s| s.bg(c(SURFACE_3)).border_color(border_high()))
                            })
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if is_ally {
                                    if let Some(r) = role {
                                        this.draft_active_role = r;
                                        this.load_draft_tier_list(cx);
                                        this.reanalyze_draft(cx);
                                    }
                                    if let Some(id) = cid {
                                        this.load_draft_build(id, cx);
                                    } else {
                                        this.open_palette(PaletteMode::DraftPick(target), window, cx);
                                    }
                                } else {
                                    this.open_palette(PaletteMode::DraftPick(target), window, cx);
                                }
                            }))
                            .child(match (cid, icon_url) {
                                (Some(_), url) => game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    url,
                                    cname.as_deref().unwrap_or("?"),
                                    38.0,
                                    8.0,
                                    c_alpha(side_accent, 0.55),
                                    true,
                                    true,
                                ),
                                (None, _) => div()
                                    .w(px(38.0))
                                    .h(px(38.0))
                                    .rounded(px(8.0))
                                    .bg(c(SURFACE_0))
                                    .border_1()
                                    .border_color(border_line())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(match role {
                                        Some(r) => svg()
                                            .path(role_icon_path(r))
                                            .size(px(16.0))
                                            .text_color(c(TEXT_DIM))
                                            .into_any_element(),
                                        None => svg()
                                            .path("diff/icon-plus.svg")
                                            .size(px(14.0))
                                            .text_color(c(TEXT_DIM))
                                            .into_any_element(),
                                    })
                                    .into_any_element(),
                            })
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
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(13.0))
                                            .text_color(if cname.is_some() {
                                                c(TEXT_PRIMARY)
                                            } else {
                                                c(TEXT_MUTED)
                                            })
                                            .child(cname.unwrap_or_else(|| "Pick champion…".into())),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .text_size(px(10.5))
                                            .text_color(c(TEXT_LOW))
                                            .when_some(role, |el, r| el.child(role_display(r)))
                                            .when(slot.is_local_player, |el| {
                                                el.child(
                                                    div()
                                                        .px(px(4.0))
                                                        .rounded(px(3.0))
                                                        .bg(c_alpha(ACCENT_GOLD, 0.16))
                                                        .font_family(FONT_MONO)
                                                        .text_size(px(9.0))
                                                        .text_color(c(ACCENT_GOLD))
                                                        .child("YOU"),
                                                )
                                            }),
                                    ),
                            )
                            // Clear slot X button when filled
                            .when(cid.is_some(), |el| {
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("draft-clr-{side_key}-{idx}")))
                                        .p(px(4.0))
                                        .rounded(px(5.0))
                                        .hover(|s| s.bg(white_a(0.08)))
                                        .cursor_pointer()
                                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                            cx.stop_propagation();
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.assign_draft_target(target, None, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("diff/icon-x.svg")
                                                .size(px(12.0))
                                                .text_color(c(TEXT_MUTED)),
                                        ),
                                )
                            })
                    })),
            )
            // Bans strip (5 slots)
            .child(
                div()
                    .mt(px(4.0))
                    .pt(px(10.0))
                    .border_t_1()
                    .border_color(border_seam())
                    .flex()
                    .flex_col()
                    .gap(px(7.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.0))
                            .text_color(c(TEXT_LOW))
                            .child(
                                svg()
                                    .path("diff/icon-ban.svg")
                                    .size(px(11.0))
                                    .text_color(c(TEXT_LOW)),
                            )
                            .child("BANS"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .children((0..5).map(|b_idx| {
                                let ban_cid = bans.get(b_idx).copied();
                                let target = if is_ally {
                                    DraftPickerTarget::AllyBan(b_idx)
                                } else {
                                    DraftPickerTarget::EnemyBan(b_idx)
                                };
                                let bname = ban_cid
                                    .map(|id| self.catalog.champion_name(id))
                                    .unwrap_or_else(|| "Empty ban".into());
                                div()
                                    .id(SharedString::from(format!("draft-{side_key}-ban-{b_idx}")))
                                    .cursor_pointer()
                                    .tooltip(move |window, cx| {
                                        let n = bname.clone();
                                        Tooltip::element(move |_, _| {
                                            tooltip_card(n.clone(), Some("Click to edit ban".into()), None, None)
                                        })
                                        .build(window, cx)
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_palette(PaletteMode::DraftPick(target), window, cx);
                                    }))
                                    .child(match ban_cid {
                                        Some(id) => game_icon(
                                            &self.image_cache,
                                            &self.rt,
                                            self.catalog.champion_icon(id),
                                            &self.catalog.champion_name(id),
                                            34.0,
                                            7.0,
                                            c_alpha(ACCENT_RED, 0.45),
                                            true,
                                            true,
                                        ),
                                        None => div()
                                            .w(px(34.0))
                                            .h(px(34.0))
                                            .rounded(px(7.0))
                                            .bg(c(SURFACE_0))
                                            .border_1()
                                            .border_color(border_line())
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                svg()
                                                    .path("diff/icon-ban.svg")
                                                    .size(px(12.0))
                                                    .text_color(c(TEXT_DIM)),
                                            )
                                            .into_any_element(),
                                    })
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_draft_build_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(build) = self.draft_build.as_ref() else {
            return div()
                .py(px(48.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .text_size(px(13.0))
                .text_color(c(TEXT_SECONDARY))
                .child(if self.draft_build_loading {
                    "Loading build sheet…"
                } else {
                    "Select a champion from your team or Pick suggestions to preview its build."
                })
                .into_any_element();
        };

        let cid = build.champion_id;
        let cname = self.catalog.champion_name(cid);
        let role = build.role;
        let mode = build.mode;
        let p_hex = rune_style_hex(build.runes.primary_style_id);
        let s_hex = rune_style_hex(build.runes.sub_style_id);

        div()
            .rounded(px(12.0))
            .bg(c(SURFACE_1))
            .border_1()
            .border_color(border_line())
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                self.catalog.champion_icon(cid),
                                &cname,
                                46.0,
                                10.0,
                                c_alpha(ACCENT_GOLD, 0.55),
                                true,
                                true,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_family(FONT_DISPLAY)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_size(px(20.0))
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(cname),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.5))
                                            .text_color(wr_tone(build.win_rate))
                                            .child(format!(
                                                "{} WR · {} PR · {}",
                                                fmt_pct(build.win_rate),
                                                fmt_pct(build.pick_rate),
                                                role.map(role_display).unwrap_or("Any")
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("draft-open-full-build")
                                    .h(px(32.0))
                                    .px(px(12.0))
                                    .rounded(px(7.0))
                                    .bg(c(SURFACE_2))
                                    .border_1()
                                    .border_color(border_high())
                                    .hover(|s| s.bg(c(SURFACE_3)))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c(TEXT_PRIMARY))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_champion(cid, role, Some(mode), cx);
                                    }))
                                    .child("Full Build")
                                    .child(
                                        svg()
                                            .path("diff/icon-chevron-right.svg")
                                            .size(px(13.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("draft-sync-runes-btn")
                                    .h(px(32.0))
                                    .px(px(13.0))
                                    .rounded(px(7.0))
                                    .bg(c(TEXT_PRIMARY))
                                    .hover(|s| s.opacity(0.92))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c(SURFACE_0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let backend = this.backend.clone();
                                        let rt = this.rt.clone();
                                        cx.spawn(async move |this, cx| {
                                            let res = rt
                                                .spawn(async move {
                                                    backend.import_champion_runes(cid, mode, role).await
                                                })
                                                .await
                                                .unwrap_or_else(|e| Err(e.to_string()));
                                            let _ = this.update(cx, |view, cx| match res {
                                                Ok(msg) => view.show_toast(msg, cx),
                                                Err(err) => view.show_toast(err, cx),
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-download.svg")
                                            .size(px(13.0))
                                            .text_color(c(SURFACE_0)),
                                    )
                                    .child("Sync Runes"),
                            ),
                    ),
            )
            // Runes + Spells + Core items compact row
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c(TEXT_LOW))
                                    .child(format!(
                                        "RUNES ({} / {})",
                                        rune_style_name(build.runes.primary_style_id),
                                        rune_style_name(build.runes.sub_style_id)
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(build.runes.selected_perk_ids.iter().take(6).enumerate().map(
                                        |(i, rid)| {
                                            let info = self.catalog.runes.get(rid);
                                            let ring = if i < 4 { p_hex } else { s_hex };
                                            game_icon(
                                                &self.image_cache,
                                                &self.rt,
                                                info.map(|r| r.icon_url.as_str()),
                                                "R",
                                                if i == 0 { 36.0 } else { 28.0 },
                                                999.0,
                                                c(ring),
                                                false,
                                                true,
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
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c(TEXT_LOW))
                                    .child("CORE ITEMS"),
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
                                            .chain(build.items.boots.iter().take(1))
                                            .map(|id| {
                                                let info = self.catalog.items.get(id);
                                                game_icon(
                                                    &self.image_cache,
                                                    &self.rt,
                                                    info.map(|i| i.icon_url.as_str()),
                                                    "IT",
                                                    34.0,
                                                    7.0,
                                                    border_high(),
                                                    false,
                                                    true,
                                                )
                                            }),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_draft_screen_legacy(&self, cx: &mut Context<Self>) -> AnyElement {
        let view_draft: &DraftState = self.draft_analyzed.as_ref().unwrap_or(&self.draft);
        let is_live = self.snapshot.draft.is_some();
        let win_prob = view_draft.win_probability.unwrap_or(50.0);
        let dmg = view_draft.ally_damage.as_ref();
        let ad_pct = dmg.map(|d| d.physical_pct).unwrap_or(50.0);
        let ap_pct = dmg.map(|d| d.magic_pct).unwrap_or(45.0);
        let true_pct = dmg.map(|d| d.true_pct).unwrap_or(5.0);

        let for_ban = self.draft_phase_tab == DraftPhaseTab::Ban;
        let candidates = build_draft_candidates(
            view_draft,
            &self.draft_tier_entries,
            &self.config.favorite_champions,
            &self.catalog,
            &self.draft_search,
            for_ban,
        );

        let active_slot_idx = self
            .draft
            .allies
            .iter()
            .position(|s| s.assigned_role == Some(self.draft_active_role))
            .unwrap_or(2);
        let next_ban_idx = self.draft.ally_bans.len().min(4);

        let _ = AugmentRarity::Gold; // keep import clean if needed

        div()
            .size_full()
            .flex()
            .items_stretch()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            // Left Ally Rail
            .child(self.render_team_rail(
                "YOUR TEAM",
                true,
                &self.draft.allies,
                &self.draft.ally_bans,
                self.draft_active_role,
                cx,
            ))
            // Center Draft Workbench
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    // Draft Header: Title, Live/Practice pill, Win Probability & AD/AP profile
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(14.0))
                            .bg(c(SURFACE_1))
                            .border_b_1()
                            .border_color(border_line())
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .font_family(FONT_DISPLAY)
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(24.0))
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child("Draft"),
                                            )
                                            .child(
                                                div()
                                                    .px(px(7.0))
                                                    .py(px(2.0))
                                                    .rounded(px(5.0))
                                                    .bg(if is_live {
                                                        c_alpha(ACCENT_EMERALD, 0.14)
                                                    } else {
                                                        white_a(0.05)
                                                    })
                                                    .border_1()
                                                    .border_color(if is_live {
                                                        c_alpha(ACCENT_EMERALD, 0.35)
                                                    } else {
                                                        border_line()
                                                    })
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(10.5))
                                                    .text_color(if is_live {
                                                        c(ACCENT_EMERALD)
                                                    } else {
                                                        c(TEXT_SECONDARY)
                                                    })
                                                    .child(if is_live {
                                                        format!("LIVE · {}", mode_label(self.draft.mode))
                                                    } else {
                                                        "PRACTICE MODE".into()
                                                    }),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .id("draft-sample-btn")
                                                    .h(px(28.0))
                                                    .px(px(10.0))
                                                    .rounded(px(6.0))
                                                    .bg(c(SURFACE_2))
                                                    .border_1()
                                                    .border_color(border_line())
                                                    .hover(|s| s.bg(c(SURFACE_3)))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .text_size(px(11.5))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.draft = create_sample_draft(&this.catalog);
                                                        this.reanalyze_draft(cx);
                                                        cx.notify();
                                                    }))
                                                    .child("Sample"),
                                            )
                                            .child(
                                                div()
                                                    .id("draft-reset-btn")
                                                    .h(px(28.0))
                                                    .px(px(10.0))
                                                    .rounded(px(6.0))
                                                    .bg(c(SURFACE_2))
                                                    .border_1()
                                                    .border_color(border_line())
                                                    .hover(|s| s.bg(c(SURFACE_3)))
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(5.0))
                                                    .text_size(px(11.5))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.draft = create_empty_draft(this.draft.mode);
                                                        this.draft_build = None;
                                                        this.reanalyze_draft(cx);
                                                        cx.notify();
                                                    }))
                                                    .child("Clear"),
                                            ),
                                    ),
                            )
                            // Win Probability + Damage Profile strip
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(18.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_baseline()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(10.5))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(c(TEXT_LOW))
                                                    .child("WIN PROB"),
                                            )
                                            .child(
                                                div()
                                                    .font_family(FONT_MONO)
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_size(px(18.0))
                                                    .text_color(if win_prob >= 50.0 {
                                                        c(ACCENT_EMERALD)
                                                    } else {
                                                        c(ACCENT_RED)
                                                    })
                                                    .child(fmt_pct(win_prob)),
                                            ),
                                    )
                                    .child(div().w(px(1.0)).h(px(18.0)).bg(border_line()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.5))
                                            .child(
                                                div()
                                                    .text_color(c(0xfbbf24))
                                                    .child(format!("AD {:.0}%", ad_pct)),
                                            )
                                            .child(
                                                div()
                                                    .text_color(c(ACCENT_SKY))
                                                    .child(format!("AP {:.0}%", ap_pct)),
                                            )
                                            .child(
                                                div()
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .child(format!("True {:.0}%", true_pct)),
                                            ),
                                    ),
                            ),
                    )
                    // Role Focus + Phase Tabs + Filter toolbar
                    .child(
                        div()
                            .px(px(20.0))
                            .py(px(10.0))
                            .border_b_1()
                            .border_color(border_seam())
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            // Phase segmented control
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
                                        (DraftPhaseTab::Pick, "Pick"),
                                        (DraftPhaseTab::Ban, "Ban"),
                                        (DraftPhaseTab::Build, "Build"),
                                    ].into_iter().map(|(pt, lbl)| {
                                        let active = self.draft_phase_tab == pt;
                                        div()
                                            .id(SharedString::from(format!("draft-phase-{pt:?}")))
                                            .h(px(26.0))
                                            .px(px(11.0))
                                            .rounded(px(5.0))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .text_size(px(12.0))
                                            .when(active, |el| {
                                                el.bg(c(TEXT_PRIMARY))
                                                    .text_color(c(SURFACE_0))
                                                    .font_weight(gpui::FontWeight::BOLD)
                                            })
                                            .when(!active, |el| {
                                                el.text_color(c(TEXT_SECONDARY))
                                                    .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.draft_phase_tab = pt;
                                                if pt == DraftPhaseTab::Build && this.draft_build.is_none() {
                                                    let cid = this
                                                        .draft_selected_champ
                                                        .or(this.draft.local_champion)
                                                        .or_else(|| {
                                                            this.draft
                                                                .allies
                                                                .iter()
                                                                .find_map(|s| s.champion_id)
                                                        });
                                                    if let Some(id) = cid {
                                                        this.load_draft_build(id, cx);
                                                    }
                                                }
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    })),
                            )
                            // Role selector pills
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .children(ROLES_FIVE.into_iter().map(|r| {
                                        let active = self.draft_active_role == r;
                                        div()
                                            .id(SharedString::from(format!("draft-role-{r:?}")))
                                            .w(px(34.0))
                                            .h(px(30.0))
                                            .rounded(px(6.0))
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(active, |el| el.bg(c(SURFACE_3)))
                                            .when(!active, |el| el.hover(|s| s.bg(white_a(0.06))))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.draft_active_role = r;
                                                this.reanalyze_draft(cx);
                                                this.load_draft_tier_list(cx);
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path(role_icon_path(r))
                                                    .size(px(16.0))
                                                    .text_color(if active {
                                                        c(ACCENT_GOLD)
                                                    } else {
                                                        c(TEXT_LOW)
                                                    }),
                                            )
                                    })),
                            )
                            .child(div().flex_1())
                            // Filter input
                            .child(
                                div()
                                    .w(px(190.0))
                                    .h(px(32.0))
                                    .px(px(9.0))
                                    .rounded(px(8.0))
                                    .bg(c(SURFACE_1))
                                    .border_1()
                                    .border_color(border_line())
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        svg()
                                            .path("diff/icon-search.svg")
                                            .size(px(13.0))
                                            .text_color(c(TEXT_LOW)),
                                    )
                                    .child(
                                        div().flex_1().min_w_0().child(
                                            Input::new(&self.draft_search_input)
                                                .appearance(false)
                                                .bordered(false)
                                                .focus_bordered(false)
                                                .h(px(26.0)),
                                        ),
                                    ),
                            ),
                    )
                    // Main Draft Body (Pick/Ban candidate grid or Build panel)
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(
                                div()
                                    .id("draft-scroll-region")
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.draft_scroll)
                                    .p(px(18.0))
                                    .child(if self.draft_phase_tab == DraftPhaseTab::Build {
                                        self.render_draft_build_panel(cx)
                                    } else {
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(8.0))
                                            .children(candidates.into_iter().enumerate().map(|(i, cand)| {
                                                let cid = cand.champion_id;
                                                let cname = self.catalog.champion_name(cid);
                                                let t_hex = tier_hex(cand.tier);
                                                div()
                                                    .id(SharedString::from(format!("draft-cand-{i}-{}", cid.0)))
                                                    .p(px(11.0))
                                                    .rounded(px(10.0))
                                                    .bg(c(SURFACE_1))
                                                    .border_1()
                                                    .border_color(border_line())
                                                    .hover(|s| s.bg(c(SURFACE_2)).border_color(border_high()))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(12.0))
                                                    .child(game_icon(
                                                        &self.image_cache,
                                                        &self.rt,
                                                        self.catalog.champion_icon(cid),
                                                        &cname,
                                                        38.0,
                                                        8.0,
                                                        c_alpha(t_hex, 0.55),
                                                        true,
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
                                                                    .gap(px(7.0))
                                                                    .child(
                                                                        div()
                                                                            .font_weight(gpui::FontWeight::BOLD)
                                                                            .text_size(px(13.5))
                                                                            .text_color(c(TEXT_PRIMARY))
                                                                            .child(cname),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .font_family(FONT_MONO)
                                                                            .font_weight(gpui::FontWeight::BOLD)
                                                                            .text_size(px(11.0))
                                                                            .text_color(c(t_hex))
                                                                            .child(tier_label(cand.tier)),
                                                                    )
                                                                    .when(cand.in_pool, |el| {
                                                                        el.child(
                                                                            div()
                                                                                .px(px(5.0))
                                                                                .rounded(px(4.0))
                                                                                .bg(c_alpha(ACCENT_GOLD, 0.14))
                                                                                .font_family(FONT_MONO)
                                                                                .text_size(px(9.5))
                                                                                .text_color(c(ACCENT_GOLD))
                                                                                .child("PINNED"),
                                                                        )
                                                                    }),
                                                            )
                                                            .child(
                                                                div()
                                                                    .truncate()
                                                                    .text_size(px(11.5))
                                                                    .text_color(c(TEXT_SECONDARY))
                                                                    .child(cand.reason),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .items_end()
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_MONO)
                                                                    .font_weight(gpui::FontWeight::BOLD)
                                                                    .text_size(px(12.5))
                                                                    .text_color(delta_tone(cand.delta))
                                                                    .child(fmt_delta(cand.delta)),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family(FONT_MONO)
                                                                    .text_size(px(10.5))
                                                                    .text_color(c(TEXT_LOW))
                                                                    .child(format!("{} WR", fmt_pct(cand.win_rate))),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(SharedString::from(format!("draft-act-{i}-{}", cid.0)))
                                                            .h(px(28.0))
                                                            .px(px(11.0))
                                                            .rounded(px(6.0))
                                                            .bg(if for_ban {
                                                                c_alpha(ACCENT_RED, 0.16)
                                                            } else {
                                                                c(TEXT_PRIMARY)
                                                            })
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .text_size(px(11.5))
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(if for_ban {
                                                                c(ACCENT_RED)
                                                            } else {
                                                                c(SURFACE_0)
                                                            })
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                if for_ban {
                                                                    this.assign_draft_target(
                                                                        DraftPickerTarget::AllyBan(next_ban_idx),
                                                                        Some(cid),
                                                                        cx,
                                                                    );
                                                                } else {
                                                                    this.assign_draft_target(
                                                                        DraftPickerTarget::AllySlot(active_slot_idx),
                                                                        Some(cid),
                                                                        cx,
                                                                    );
                                                                    this.draft_phase_tab = DraftPhaseTab::Build;
                                                                    this.load_draft_build(cid, cx);
                                                                }
                                                            }))
                                                            .child(if for_ban { "Ban" } else { "Pick" }),
                                                    )
                                            }))
                                            .into_any_element()
                                    }),
                            )
                            .child(Scrollbar::vertical(&self.draft_scroll)),
                    ),
            )
            // Right Enemy Rail
            .child(self.render_team_rail(
                "ENEMY TEAM",
                false,
                &self.draft.enemies,
                &self.draft.enemy_bans,
                self.draft_active_role,
                cx,
            ))
            .into_any_element()
    }
}
