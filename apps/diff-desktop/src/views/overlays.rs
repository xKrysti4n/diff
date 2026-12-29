//! Stage 2.5: Global chrome & overlays — Top Bar, Live Match `DraftBanner`, Bottom Utility Bar,
//! Modal Dialogs (HUD, League Client / Mock Scenarios, Shortcuts, Feedback), Command Palette
//! (`Ctrl+K` / Pin / Draft Picker / Augment Champion Filter), and Toast notifications.

use diff_types::{AppPhase, FeedbackCategory, MockScenario};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, ACCENT_SKY, DANGER_CLOSE, FONT_DISPLAY, FONT_MONO,
    FONT_SANS, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_LOW, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, black_a, border_high, border_line, border_seam, c, c_alpha,
    game_icon, led_dot, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, MouseButton, Window, WindowControlArea, div, point, px, svg,
};
use gpui_component::input::Input;

use crate::data::{UpdateStatus, mode_label};
use crate::models::{
    ActiveDialog, AppTab, DraftPickerTarget, PaletteItem, PaletteMode, build_palette_items,
};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    pub fn render_top_chrome_legacy(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let cur = self.nav.current();
        let accent = self.active_accent_hex();
        let is_maximized = window.is_maximized();
        let patch = self.catalog.patch.clone();
        let hud_running = self.overlay_running;

        let nav_tabs = [
            (AppTab::TierList, "Tier List", "diff/icon-chart.svg", false, ""),
            (AppTab::Champion, "Builds", "diff/icon-anvil.svg", false, ""),
            (
                AppTab::Draft,
                "Draft",
                "diff/icon-swords.svg",
                self.snapshot.phase == AppPhase::ChampSelect,
                "live",
            ),
            (
                AppTab::Augments,
                "Augments",
                "diff/icon-diamond.svg",
                self.snapshot.phase == AppPhase::InGame,
                "ingame",
            ),
        ];

        let update_badge: Option<String> = match &self.update_state.status {
            UpdateStatus::Available { version, .. } => Some(format!("Update v{version}")),
            UpdateStatus::Downloading { progress, .. } => Some(format!("Updating {progress}%")),
            UpdateStatus::Installing { .. } => Some("Installing…".into()),
            _ => None,
        };

        div()
            .h(px(46.0))
            .w_full()
            .flex_shrink_0()
            .bg(c(SURFACE_0))
            .border_b_1()
            .border_color(border_seam())
            .flex()
            .items_center()
            .justify_between()
            .pl(px(14.0))
            // Left: Brand + Patch + Navigation Tabs
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    // Brand button
                    .child(
                        div()
                            .id("top-brand")
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(AppTab::TierList, None, None, cx);
                            }))
                            .child(
                                div()
                                    .relative()
                                    .w(px(22.0))
                                    .h(px(19.0))
                                    .child(
                                        svg()
                                            .path("diff/brand-mark-base.svg")
                                            .w(px(22.0))
                                            .h(px(19.0))
                                            .text_color(c(TEXT_PRIMARY)),
                                    )
                                    .child(
                                        svg()
                                            .path("diff/brand-mark-accent.svg")
                                            .absolute()
                                            .inset_0()
                                            .w(px(22.0))
                                            .h(px(19.0))
                                            .text_color(c(accent)),
                                    ),
                            )
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(15.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("diff"),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(white_a(0.04))
                                    .border_1()
                                    .border_color(border_line())
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_MUTED))
                                    .child(patch),
                            ),
                    )
                    // Primary Tabs
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .children(nav_tabs.into_iter().enumerate().map(
                                |(idx, (tab, label, icon_path, has_led, led_state))| {
                                    let active = cur.tab == tab;
                                    div()
                                        .id(("top-nav-tab", idx))
                                        .relative()
                                        .h(px(32.0))
                                        .px(px(11.0))
                                        .rounded(px(7.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .when(active, |el| {
                                            el.bg(c_alpha(accent, 0.12))
                                                .border_1()
                                                .border_color(c_alpha(accent, 0.30))
                                        })
                                        .when(!active, |el| {
                                            el.border_1()
                                                .border_color(gpui::hsla(0.0, 0.0, 0.0, 0.0))
                                                .hover(|s| s.bg(white_a(0.04)))
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.navigate(tab, None, None, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path(icon_path)
                                                .size(px(13.0))
                                                .text_color(if active {
                                                    c(accent)
                                                } else {
                                                    c(TEXT_MUTED)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .font_family(FONT_SANS)
                                                .font_weight(if active {
                                                    gpui::FontWeight::SEMIBOLD
                                                } else {
                                                    gpui::FontWeight::MEDIUM
                                                })
                                                .text_size(px(12.5))
                                                .text_color(if active {
                                                    c(TEXT_PRIMARY)
                                                } else {
                                                    c(TEXT_SECONDARY)
                                                })
                                                .child(label),
                                        )
                                        .when(has_led, |el| el.child(led_dot(led_state, true)))
                                },
                            )),
                    ),
            )
            // Center draggable spacer
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            // Right: Ctrl+K Trigger, Update Badge, HUD Button, Native Window Controls
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    // Quick Search (`Ctrl K`)
                    .child(
                        div()
                            .id("top-cmd-k")
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(SURFACE_2)).border_color(border_high()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_palette(PaletteMode::Find, window, cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-search.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_MUTED)),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_MUTED))
                                    .child("Search"),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .bg(c(SURFACE_2))
                                    .border_1()
                                    .border_color(border_line())
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_LOW))
                                    .child("Ctrl K"),
                            ),
                    )
                    // Update available pill
                    .when_some(update_badge, |el, ver| {
                        el.child(
                            div()
                                .id("top-update-pill")
                                .h(px(28.0))
                                .px(px(9.0))
                                .rounded(px(6.0))
                                .bg(c_alpha(ACCENT_GOLD, 0.14))
                                .border_1()
                                .border_color(c_alpha(ACCENT_GOLD, 0.35))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(AppTab::Settings, None, None, cx);
                                }))
                                .child(
                                    svg()
                                        .path("diff/icon-download.svg")
                                        .size(px(12.0))
                                        .text_color(c(ACCENT_GOLD)),
                                )
                                .child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(11.0))
                                        .text_color(c(ACCENT_GOLD))
                                        .child(ver),
                                ),
                        )
                    })
                    // Overlay HUD toggle button
                    .child(
                        div()
                            .id("top-hud-btn")
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .border_1()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .when(hud_running, |el| {
                                el.bg(c_alpha(ACCENT_EMERALD, 0.14))
                                    .border_color(c_alpha(ACCENT_EMERALD, 0.35))
                            })
                            .when(!hud_running, |el| {
                                el.bg(c(SURFACE_1))
                                    .border_color(border_line())
                                    .hover(|s| s.bg(c(SURFACE_2)).border_color(border_high()))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_dialog = if this.active_dialog == Some(ActiveDialog::Hud)
                                {
                                    None
                                } else {
                                    Some(ActiveDialog::Hud)
                                };
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-layers.svg")
                                    .size(px(12.0))
                                    .text_color(if hud_running {
                                        c(ACCENT_EMERALD)
                                    } else {
                                        c(TEXT_SECONDARY)
                                    }),
                            )
                            .child(
                                div()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(11.5))
                                    .text_color(if hud_running {
                                        c(ACCENT_EMERALD)
                                    } else {
                                        c(TEXT_PRIMARY)
                                    })
                                    .child("HUD"),
                            ),
                    )
                    // Window controls
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(46.0))
                            .ml(px(4.0))
                            .child(
                                div()
                                    .id("win-min")
                                    .w(px(42.0))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .window_control_area(WindowControlArea::Min)
                                    .hover(|s| s.bg(white_a(0.08)))
                                    .child(
                                        svg()
                                            .path("diff/icon-minus.svg")
                                            .size(px(13.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("win-max")
                                    .w(px(42.0))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .window_control_area(WindowControlArea::Max)
                                    .hover(|s| s.bg(white_a(0.08)))
                                    .child(
                                        svg()
                                            .path(if is_maximized {
                                                "diff/icon-layers.svg"
                                            } else {
                                                "diff/icon-square.svg"
                                            })
                                            .size(px(12.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("win-close")
                                    .w(px(44.0))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .window_control_area(WindowControlArea::Close)
                                    .hover(|s| s.bg(c(DANGER_CLOSE)))
                                    .child(
                                        svg()
                                            .path("diff/icon-x.svg")
                                            .size(px(14.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_draft_banner_legacy(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.snapshot.phase {
            AppPhase::ChampSelect => {
                let Some(draft) = self.snapshot.draft.as_ref() else {
                    return div().into_any_element();
                };
                let local_champ = draft.local_champion;
                let cname = local_champ
                    .map(|id| self.catalog.champion_name(id))
                    .unwrap_or_else(|| "Selecting champion".into());
                let cicon = local_champ.and_then(|id| self.catalog.champion_icon(id));
                let mode_str = mode_label(draft.mode);
                let wp = draft.win_probability.unwrap_or(50.0);
                let dmg = draft.ally_damage.as_ref();
                let bench: Vec<_> = draft.bench_champions.iter().copied().take(5).collect();

                div()
                    .h(px(42.0))
                    .w_full()
                    .flex_shrink_0()
                    .bg(c(SURFACE_1))
                    .border_b_1()
                    .border_color(c_alpha(ACCENT_EMERALD, 0.25))
                    .px(px(18.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(led_dot("live", false))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.0))
                                    .text_color(c(ACCENT_EMERALD))
                                    .child("CHAMP SELECT"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_MUTED))
                                    .child(mode_str),
                            )
                            .when_some(local_champ, |el, _| {
                                el.child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    cicon,
                                    &cname,
                                    24.0,
                                    5.0,
                                    border_high(),
                                    true,
                                    true,
                                ))
                            })
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(cname),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.5))
                                    .text_color(c(ACCENT_SKY))
                                    .child(format!("Win {wp:.1}%")),
                            )
                            .when_some(dmg, |el, d| {
                                el.child(
                                    div()
                                        .font_family(FONT_MONO)
                                        .text_size(px(11.0))
                                        .text_color(c(TEXT_SECONDARY))
                                        .child(format!(
                                            "AD {:.0}% · AP {:.0}%",
                                            d.physical_pct, d.magic_pct
                                        )),
                                )
                            })
                            .when(!bench.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .ml(px(6.0))
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(c(TEXT_LOW))
                                                .child("Bench:"),
                                        )
                                        .children(bench.into_iter().map(|bid| {
                                            let bname = self.catalog.champion_name(bid);
                                            let bicon = self.catalog.champion_icon(bid);
                                            game_icon(
                                                &self.image_cache,
                                                &self.rt,
                                                bicon,
                                                &bname,
                                                20.0,
                                                4.0,
                                                border_line(),
                                                true,
                                                true,
                                            )
                                        })),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when_some(local_champ, |el, cid| {
                                let dmode = draft.mode;
                                el.child(
                                    div()
                                        .id("banner-open-build")
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(c(SURFACE_2))
                                        .border_1()
                                        .border_color(border_high())
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c(SURFACE_3)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_champion(cid, None, Some(dmode), cx);
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(c(TEXT_PRIMARY))
                                                .child("Build"),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .id("banner-open-draft")
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(6.0))
                                    .bg(c(TEXT_PRIMARY))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.navigate(AppTab::Draft, None, None, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(SURFACE_0))
                                            .child("Open Draft"),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
            AppPhase::InGame => {
                let Some(live) = self.snapshot.live_game.as_ref() else {
                    return div().into_any_element();
                };
                let cid = Some(live.champion_id);
                let cname = self.catalog.champion_name(live.champion_id);
                let cicon = self.catalog.champion_icon(live.champion_id);
                let total_secs = live.game_time_secs.max(0.0) as u32;
                let mins = total_secs / 60;
                let secs = total_secs % 60;
                let mode_str = mode_label(live.mode);
                let lmode = live.mode;

                div()
                    .h(px(42.0))
                    .w_full()
                    .flex_shrink_0()
                    .bg(c(SURFACE_1))
                    .border_b_1()
                    .border_color(c_alpha(ACCENT_SKY, 0.28))
                    .px(px(18.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(led_dot("ingame", false))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(11.0))
                                    .text_color(c(ACCENT_SKY))
                                    .child("IN GAME"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_MUTED))
                                    .child(mode_str),
                            )
                            .when_some(cid, |el, _| {
                                el.child(game_icon(
                                    &self.image_cache,
                                    &self.rt,
                                    cicon,
                                    &cname,
                                    24.0,
                                    5.0,
                                    border_high(),
                                    true,
                                    true,
                                ))
                            })
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(cname),
                            )
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(format!("{mins:02}:{secs:02} · Lv {}", live.level)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when_some(cid, |el, champion_id| {
                                el.child(
                                    div()
                                        .id("banner-ingame-build")
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(c(SURFACE_2))
                                        .border_1()
                                        .border_color(border_high())
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c(SURFACE_3)))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_champion(champion_id, None, Some(lmode), cx);
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .text_color(c(TEXT_PRIMARY))
                                                .child("Build"),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .id("banner-ingame-augments")
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(6.0))
                                    .bg(c(TEXT_PRIMARY))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.navigate(AppTab::Augments, None, None, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(SURFACE_0))
                                            .child("Augments"),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    pub fn render_bottom_bar_legacy(&self, cx: &mut Context<Self>) -> AnyElement {
        let lcu_connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let (led_state, client_label) = match self.snapshot.phase {
            AppPhase::InGame => ("ingame", "In Game"),
            AppPhase::ChampSelect => ("live", "Champ Select"),
            AppPhase::Lobby => ("connected", "Client Lobby"),
            AppPhase::Disconnected => {
                if lcu_connected {
                    ("connected", "Client Connected")
                } else {
                    ("offline", "League Client Offline")
                }
            }
        };

        let pinned: Vec<_> = self
            .config
            .favorite_champions
            .iter()
            .copied()
            .take(10)
            .collect();
        let settings_active = self.nav.current().tab == AppTab::Settings;

        div()
            .h(px(36.0))
            .w_full()
            .flex_shrink_0()
            .bg(c(SURFACE_0))
            .border_t_1()
            .border_color(border_seam())
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            // Left: Client status + Pinned favorites strip
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    // League Client status button
                    .child(
                        div()
                            .id("bottom-client-btn")
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(white_a(0.05)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_dialog =
                                    if this.active_dialog == Some(ActiveDialog::Client) {
                                        None
                                    } else {
                                        Some(ActiveDialog::Client)
                                    };
                                cx.notify();
                            }))
                            .child(led_dot(led_state, false))
                            .child(
                                div()
                                    .font_size_11()
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(client_label),
                            ),
                    )
                    // Hairline divider
                    .child(div().w(px(1.0)).h(px(14.0)).bg(border_line()))
                    // Pinned favorites strip
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c(TEXT_LOW))
                                    .child("PINNED"),
                            )
                            .children(pinned.into_iter().enumerate().map(|(i, cid)| {
                                let name = self.catalog.champion_name(cid);
                                let icon = self.catalog.champion_icon(cid);
                                div()
                                    .id(("bottom-pin", i))
                                    .cursor_pointer()
                                    .rounded(px(5.0))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_champion(cid, None, None, cx);
                                    }))
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        icon,
                                        &name,
                                        20.0,
                                        4.0,
                                        border_high(),
                                        true,
                                        true,
                                    ))
                            }))
                            .child(
                                div()
                                    .id("bottom-pin-add")
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(4.0))
                                    .bg(c(SURFACE_2))
                                    .border_1()
                                    .border_color(border_line())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(c(SURFACE_3)).border_color(border_high()))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_palette(PaletteMode::Pin, window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-plus.svg")
                                            .size(px(11.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            ),
                    ),
            )
            // Right: Shortcuts, Feedback, Settings
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("bottom-shortcuts-btn")
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(white_a(0.05)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_dialog = Some(ActiveDialog::Shortcuts);
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-keyboard.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_MUTED)),
                            )
                            .child(
                                div()
                                    .font_size_11()
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("?"),
                            ),
                    )
                    .child(
                        div()
                            .id("bottom-feedback-btn")
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(white_a(0.05)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.feedback.error = None;
                                this.feedback.sent = false;
                                this.active_dialog = Some(ActiveDialog::Feedback);
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-message.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_MUTED)),
                            )
                            .child(
                                div()
                                    .font_size_11()
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Feedback"),
                            ),
                    )
                    .child(
                        div()
                            .id("bottom-settings-btn")
                            .h(px(24.0))
                            .px(px(8.0))
                            .rounded(px(5.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .cursor_pointer()
                            .when(settings_active, |el| el.bg(white_a(0.08)))
                            .hover(|s| s.bg(white_a(0.05)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.navigate(AppTab::Settings, None, None, cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-settings.svg")
                                    .size(px(12.0))
                                    .text_color(if settings_active {
                                        c(TEXT_PRIMARY)
                                    } else {
                                        c(TEXT_MUTED)
                                    }),
                            )
                            .child(
                                div()
                                    .font_size_11()
                                    .text_color(if settings_active {
                                        c(TEXT_PRIMARY)
                                    } else {
                                        c(TEXT_SECONDARY)
                                    })
                                    .child("Settings"),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_active_dialog(&self, dlg: ActiveDialog, cx: &mut Context<Self>) -> AnyElement {
        let (title, width, content): (&str, f32, AnyElement) = match dlg {
            ActiveDialog::Hud => ("Overlay HUD", 400.0, self.render_dialog_hud(cx)),
            ActiveDialog::Client => ("League Client", 430.0, self.render_dialog_client(cx)),
            ActiveDialog::Shortcuts => {
                ("Keyboard Shortcuts", 420.0, self.render_dialog_shortcuts())
            }
            ActiveDialog::Feedback => ("Send Feedback", 470.0, self.render_dialog_feedback(cx)),
        };

        div()
            .id("dialog-backdrop")
            .absolute()
            .inset_0()
            .bg(black_a(0.68))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.active_dialog = None;
                    window.focus(&this.root_focus, cx);
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(width))
                    .rounded(px(14.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_high())
                    .shadow(vec![BoxShadow {
                        color: black_a(0.75),
                        offset: point(px(0.0), px(24.0)),
                        blur_radius: px(48.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header
                    .child(
                        div()
                            .h(px(46.0))
                            .px(px(18.0))
                            .border_b_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(15.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .id("dialog-close")
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(white_a(0.08)))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.active_dialog = None;
                                        window.focus(&this.root_focus, cx);
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-x.svg")
                                            .size(px(14.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            ),
                    )
                    // Body
                    .child(div().p(px(18.0)).child(content)),
            )
            .into_any_element()
    }

    fn render_dialog_hud(&self, cx: &mut Context<Self>) -> AnyElement {
        let running = self.overlay_running;
        let locked = self.overlay_click_through;

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(c(TEXT_SECONDARY))
                    .child("Control the standalone in-game HUD overlay directly without leaving your current view."),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("dlg-hud-toggle")
                            .flex_1()
                            .h(px(36.0))
                            .rounded(px(8.0))
                            .bg(if running { c(SURFACE_2) } else { c(TEXT_PRIMARY) })
                            .border_1()
                            .border_color(if running {
                                c_alpha(ACCENT_RED, 0.35)
                            } else {
                                c(TEXT_PRIMARY)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if running {
                                    this.stop_overlay(cx);
                                } else {
                                    this.launch_overlay(cx);
                                }
                            }))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.5))
                                    .text_color(if running {
                                        c(ACCENT_RED)
                                    } else {
                                        c(SURFACE_0)
                                    })
                                    .child(if running { "Stop Overlay" } else { "Launch Overlay" }),
                            ),
                    )
                    .child(
                        div()
                            .id("dlg-hud-lock")
                            .h(px(36.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .bg(c(SURFACE_2))
                            .border_1()
                            .border_color(border_high())
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(SURFACE_3)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_overlay_lock(cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-lock.svg")
                                    .size(px(13.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(if locked { "Unlock" } else { "Click-through" }),
                            ),
                    ),
            )
            .child(
                div()
                    .id("dlg-hud-settings")
                    .pt(px(4.0))
                    .text_size(px(12.0))
                    .text_color(c(ACCENT_SKY))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings_section = crate::models::SettingsSection::Overlay;
                        this.navigate(AppTab::Settings, None, None, cx);
                    }))
                    .child("Open full Overlay HUD settings →"),
            )
            .into_any_element()
    }

    fn render_dialog_client(&self, cx: &mut Context<Self>) -> AnyElement {
        let connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let port = self
            .lcu_status
            .as_ref()
            .and_then(|s| s.port)
            .map(|p| format!("Port {p}"))
            .unwrap_or_else(|| "Not connected".into());

        let scenarios = [
            (MockScenario::Disconnected, "Mock Off", "Return to live client detection"),
            (MockScenario::RankedChampSelect, "Ranked Draft", "Simulate 5v5 Ranked Champ Select"),
            (MockScenario::AramMayhemChampSelect, "ARAM Mayhem Draft", "Simulate ARAM Mayhem lobby & bench"),
            (MockScenario::AramMayhemInGame, "ARAM Mayhem In-Game", "Simulate live roll with 3 detected augments"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .rounded(px(9.0))
                    .bg(c(SURFACE_2))
                    .border_1()
                    .border_color(border_line())
                    .px(px(14.0))
                    .py(px(11.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .child(led_dot(if connected { "live" } else { "offline" }, false))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_size(px(12.5))
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(if connected {
                                                "League Client Connected"
                                            } else {
                                                "League Client Offline"
                                            }),
                                    )
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.0))
                                            .text_color(c(TEXT_MUTED))
                                            .child(port),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("dlg-client-check")
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(6.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_high())
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(c(SURFACE_3)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_lcu_status(cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("Check LCU"),
                            ),
                    ),
            )
            .when(self.config.mock_mode, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(c(TEXT_LOW))
                                .child("MOCK SCENARIOS"),
                        )
                        .children(scenarios.into_iter().enumerate().map(
                            |(i, (sc, label, desc))| {
                                let active = self.mock_scenario == sc;
                                div()
                                    .id(("dlg-mock-sc", i))
                                    .rounded(px(8.0))
                                    .px(px(12.0))
                                    .py(px(9.0))
                                    .border_1()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .when(active, |d| {
                                        d.bg(c_alpha(ACCENT_GOLD, 0.12))
                                            .border_color(c_alpha(ACCENT_GOLD, 0.35))
                                    })
                                    .when(!active, |d| {
                                        d.bg(c(SURFACE_2))
                                            .border_color(border_line())
                                            .hover(|s| s.bg(c(SURFACE_3)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_mock_scenario(sc, cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_size(px(12.5))
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child(label),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(c(TEXT_MUTED))
                                                    .child(desc),
                                            ),
                                    )
                                    .when(active, |d| {
                                        d.child(
                                            svg()
                                                .path("diff/icon-check.svg")
                                                .size(px(14.0))
                                                .text_color(c(ACCENT_GOLD)),
                                        )
                                    })
                            },
                        )),
                )
            })
            .into_any_element()
    }

    fn render_dialog_shortcuts(&self) -> AnyElement {
        let pairs = [
            ("Ctrl + K", "Open Command Palette (search champions & pages)"),
            ("Alt + 1 / 2 / 3 / 4", "Switch between Tier List, Builds, Draft, Augments"),
            ("Alt + ← / →", "Navigate workspace history back / forward"),
            ("/", "Focus Tier List champion search"),
            ("Esc", "Close dialog, palette, menu, or clear search"),
            ("?", "Show this keyboard shortcuts sheet"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .children(pairs.into_iter().map(|(keys, desc)| {
                div()
                    .rounded(px(8.0))
                    .bg(c(SURFACE_2))
                    .border_1()
                    .border_color(border_line())
                    .px(px(12.0))
                    .py(px(9.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(14.0))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(desc),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_high())
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_PRIMARY))
                            .child(keys),
                    )
            }))
            .into_any_element()
    }

    fn render_dialog_feedback(&self, cx: &mut Context<Self>) -> AnyElement {
        let categories = [
            (FeedbackCategory::Bug, "Bug"),
            (FeedbackCategory::Feature, "Feature"),
            (FeedbackCategory::Data, "Data"),
            (FeedbackCategory::Other, "Other"),
        ];
        let active_cat = self.feedback.category;
        let include_diag = self.feedback.include_diagnostics;
        let submitting = self.feedback.submitting;
        let err = self.feedback.error.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            // Category pills
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .children(categories.into_iter().enumerate().map(|(i, (cat, label))| {
                        let active = active_cat == cat;
                        div()
                            .id(("fb-cat", i))
                            .h(px(28.0))
                            .px(px(11.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .when(active, |el| {
                                el.bg(c(TEXT_PRIMARY))
                                    .text_color(c(SURFACE_0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                            })
                            .when(!active, |el| {
                                el.bg(c(SURFACE_2))
                                    .border_1()
                                    .border_color(border_line())
                                    .text_color(c(TEXT_SECONDARY))
                                    .hover(|s| s.text_color(c(TEXT_PRIMARY)))
                            })
                            .text_size(px(12.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.feedback.category = cat;
                                cx.notify();
                            }))
                            .child(label)
                    })),
            )
            // Author
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("Your name or Discord handle (optional)"),
                    )
                    .child(Input::new(&self.feedback_author_input)),
            )
            // Message
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(c(TEXT_SECONDARY))
                            .child("Message"),
                    )
                    .child(Input::new(&self.feedback_msg_input)),
            )
            // Diagnostics toggle
            .child(
                div()
                    .id("fb-diag-toggle")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.feedback.include_diagnostics = !this.feedback.include_diagnostics;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(16.0))
                            .h(px(16.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(if include_diag {
                                c(TEXT_PRIMARY)
                            } else {
                                border_high()
                            })
                            .bg(if include_diag {
                                c(TEXT_PRIMARY)
                            } else {
                                c(SURFACE_2)
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(include_diag, |el| {
                                el.child(
                                    svg()
                                        .path("diff/icon-check.svg")
                                        .size(px(11.0))
                                        .text_color(c(SURFACE_0)),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child("Include app version, patch, and client phase diagnostics"),
                    ),
            )
            .when_some(err, |el, msg| {
                el.child(
                    div()
                        .rounded(px(7.0))
                        .bg(c_alpha(ACCENT_RED, 0.12))
                        .border_1()
                        .border_color(c_alpha(ACCENT_RED, 0.35))
                        .px(px(10.0))
                        .py(px(8.0))
                        .text_size(px(12.0))
                        .text_color(c(ACCENT_RED))
                        .child(msg),
                )
            })
            // Footer buttons
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("fb-cancel")
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(7.0))
                            .bg(c(SURFACE_2))
                            .border_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.active_dialog = None;
                                window.focus(&this.root_focus, cx);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Cancel"),
                            ),
                    )
                    .child(
                        div()
                            .id("fb-submit")
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(7.0))
                            .bg(c(TEXT_PRIMARY))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.feedback.submitting {
                                    this.submit_feedback(cx);
                                }
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-send.svg")
                                    .size(px(12.0))
                                    .text_color(c(SURFACE_0)),
                            )
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_size(px(12.0))
                                    .text_color(c(SURFACE_0))
                                    .child(if submitting { "Sending..." } else { "Send Feedback" }),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_command_palette(
        &self,
        mode: PaletteMode,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items = build_palette_items(
            &self.catalog,
            mode,
            &self.config.favorite_champions,
            &self.palette_query,
        );
        let active_idx = self.palette_active_idx.min(items.len().saturating_sub(1));

        let header_badge = match mode {
            PaletteMode::Find => "JUMP TO CHAMPION OR PAGE",
            PaletteMode::Pin => "PIN / UNPIN FAVORITE CHAMPIONS",
            PaletteMode::DraftPick(DraftPickerTarget::AllySlot(_)) => "PICK ALLY CHAMPION",
            PaletteMode::DraftPick(DraftPickerTarget::EnemySlot(_)) => "PICK ENEMY CHAMPION",
            PaletteMode::DraftPick(DraftPickerTarget::AllyBan(_)) => "SELECT ALLY BAN",
            PaletteMode::DraftPick(DraftPickerTarget::EnemyBan(_)) => "SELECT ENEMY BAN",
            PaletteMode::AugmentChampionFilter => "FILTER AUGMENTS BY CHAMPION",
        };

        let clear_button: Option<AnyElement> = match mode {
            PaletteMode::DraftPick(target) => Some(
                div()
                    .id("palette-clear-slot")
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .bg(c(SURFACE_2))
                    .border_1()
                    .border_color(border_line())
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(SURFACE_3)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.palette_mode = None;
                        window.focus(&this.root_focus, cx);
                        this.assign_draft_target(target, None, cx);
                    }))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child("Clear slot"),
                    )
                    .into_any_element(),
            ),
            PaletteMode::AugmentChampionFilter if self.augments.champion_filter.is_some() => Some(
                div()
                    .id("palette-clear-aug-champ")
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(5.0))
                    .bg(c(SURFACE_2))
                    .border_1()
                    .border_color(border_line())
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(SURFACE_3)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.palette_mode = None;
                        window.focus(&this.root_focus, cx);
                        this.augments.champion_filter = None;
                        this.load_augment_tier_list(None, cx);
                    }))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child("All champions"),
                    )
                    .into_any_element(),
            ),
            _ => None,
        };

        let rows: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .take(12)
            .map(|(idx, item)| {
                let is_active = idx == active_idx;
                let item_clone = item.clone();
                match item {
                    PaletteItem::Page(_, label) => div()
                        .id(("palette-row", idx))
                        .h(px(38.0))
                        .px(px(12.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .when(is_active, |el| el.bg(c(SURFACE_3)))
                        .when(!is_active, |el| el.hover(|s| s.bg(c(SURFACE_2))))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.apply_palette_item(mode, item_clone.clone(), window, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .child(
                                    svg()
                                        .path("diff/icon-chevron-right.svg")
                                        .size(px(13.0))
                                        .text_color(c(ACCENT_GOLD)),
                                )
                                .child(
                                    div()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(13.0))
                                        .text_color(c(TEXT_PRIMARY))
                                        .child(*label),
                                ),
                        )
                        .child(
                            div()
                                .font_family(FONT_MONO)
                                .text_size(px(10.5))
                                .text_color(c(TEXT_DIM))
                                .child("PAGE"),
                        )
                        .into_any_element(),
                    PaletteItem::Champion(cid) => {
                        let name = self.catalog.champion_name(*cid);
                        let icon = self.catalog.champion_icon(*cid);
                        let title = self
                            .catalog
                            .champions
                            .get(cid)
                            .map(|c| c.title.clone())
                            .unwrap_or_default();
                        let pinned = self.config.favorite_champions.contains(cid);

                        div()
                            .id(("palette-row", idx))
                            .h(px(40.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .when(is_active, |el| el.bg(c(SURFACE_3)))
                            .when(!is_active, |el| el.hover(|s| s.bg(c(SURFACE_2))))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_palette_item(mode, item_clone.clone(), window, cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        icon,
                                        &name,
                                        26.0,
                                        6.0,
                                        border_high(),
                                        true,
                                        true,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_size(px(13.0))
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child(name),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(c(TEXT_MUTED))
                                                    .child(title),
                                            ),
                                    ),
                            )
                            .when(pinned, |el| {
                                el.child(
                                    svg()
                                        .path("diff/icon-pin.svg")
                                        .size(px(12.0))
                                        .text_color(c(ACCENT_GOLD)),
                                )
                            })
                            .into_any_element()
                    }
                }
            })
            .collect();

        div()
            .id("palette-backdrop")
            .absolute()
            .inset_0()
            .bg(black_a(0.62))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(88.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.close_palette(window, cx);
                }),
            )
            .child(
                div()
                    .w(px(540.0))
                    .rounded(px(14.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_high())
                    .shadow(vec![BoxShadow {
                        color: black_a(0.8),
                        offset: point(px(0.0), px(28.0)),
                        blur_radius: px(56.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // Header row
                    .child(
                        div()
                            .px(px(14.0))
                            .pt(px(10.0))
                            .pb(px(6.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_LOW))
                                    .child(header_badge),
                            )
                            .when_some(clear_button, |el, btn| el.child(btn)),
                    )
                    // Input bar
                    .child(
                        div()
                            .px(px(14.0))
                            .pb(px(10.0))
                            .border_b_1()
                            .border_color(border_line())
                            .child(Input::new(&self.palette_input)),
                    )
                    // Results
                    .child(
                        div()
                            .p(px(8.0))
                            .max_h(px(400.0))
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .when(rows.is_empty(), |el| {
                                el.child(
                                    div()
                                        .py(px(26.0))
                                        .flex()
                                        .justify_center()
                                        .text_size(px(12.5))
                                        .text_color(c(TEXT_MUTED))
                                        .child("No matching champions or pages"),
                                )
                            })
                            .children(rows),
                    )
                    // Footer hint
                    .child(
                        div()
                            .h(px(30.0))
                            .px(px(14.0))
                            .border_t_1()
                            .border_color(border_line())
                            .bg(c(SURFACE_0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.5))
                                    .text_color(c(TEXT_DIM))
                                    .child("↑↓ navigate · Enter select · Esc close"),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub fn render_toast(&self, msg: &str) -> AnyElement {
        div()
            .absolute()
            .bottom(px(50.0))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .px(px(14.0))
                    .py(px(9.0))
                    .rounded(px(10.0))
                    .bg(c_alpha(SURFACE_2, 0.96))
                    .border_1()
                    .border_color(border_high())
                    .shadow(vec![BoxShadow {
                        color: black_a(0.65),
                        offset: point(px(0.0), px(12.0)),
                        blur_radius: px(28.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        svg()
                            .path("diff/icon-check.svg")
                            .size(px(13.0))
                            .text_color(c(ACCENT_EMERALD)),
                    )
                    .child(
                        div()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_size(px(12.5))
                            .text_color(c(TEXT_PRIMARY))
                            .child(msg.to_string()),
                    ),
            )
            .into_any_element()
    }
}

trait BottomTextHelper {
    fn font_size_11(self) -> Self;
}

impl BottomTextHelper for gpui::Div {
    fn font_size_11(self) -> Self {
        self.text_size(px(11.5))
    }
}
