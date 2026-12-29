//! Shell chrome ported 1:1 from `App.tsx` + `shell.css`:
//! `.ds-chrome` (52px top bar), `.ds-live` (`DraftBanner`) and `.ds-bottom-bar` (48px).

use diff_types::AppPhase;
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, DANGER_CLOSE, FONT_DISPLAY, FONT_MONO, FONT_SANS,
    PATYNA_ACCENT, PATYNA_COAL, PATYNA_HOVER, PATYNA_SURFACE, PATYNA_TEXT_PRIMARY,
    PATYNA_TEXT_SECONDARY, SURFACE_1, SURFACE_2, TEXT_LOW, TEXT_PRIMARY, TEXT_SECONDARY,
    border_line, c, c_alpha, game_icon, led_dot, patyna_border, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Window, WindowControlArea, div, linear_color_stop, linear_gradient, px,
    svg,
};

use crate::data::{UpdateStatus, fmt_pct, mode_label};
use crate::models::{ActiveDialog, AppTab, PaletteMode};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    pub fn render_top_chrome(&self, window: &Window, _cx: &mut Context<Self>) -> AnyElement {
        let cur = self.nav.current();
        let is_patyna = matches!(cur.tab, AppTab::TierList | AppTab::Champion | AppTab::Draft);
        let accent = self.active_accent_hex();
        let is_maximized = window.is_maximized();
        let patch = self.catalog.patch.clone();
        let hud_running = self.overlay_running;
        let vp_w = f32::from(window.viewport_size().width);
        let pad = (vp_w * 0.02).clamp(16.0, 26.0);
        let bar_bg = if is_patyna {
            c(PATYNA_COAL)
        } else {
            c(SURFACE_1)
        };
        let bar_border = if is_patyna {
            patyna_border()
        } else {
            border_line()
        };
        let primary_txt = if is_patyna {
            c(PATYNA_TEXT_PRIMARY)
        } else {
            c(0xffffff)
        };
        let secondary_txt = if is_patyna {
            c(PATYNA_TEXT_SECONDARY)
        } else {
            c(TEXT_SECONDARY)
        };
        let quick_bg = if is_patyna {
            c(PATYNA_SURFACE)
        } else {
            c(SURFACE_2)
        };
        let quick_hover = if is_patyna {
            c(PATYNA_HOVER)
        } else {
            c(0x1c1e28)
        };

        let nav_tabs = [
            (
                AppTab::TierList,
                "Tier List",
                "diff/icon-chart.svg",
                false,
                "",
            ),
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
            .h(px(52.0))
            .w_full()
            .flex_shrink_0()
            .bg(bar_bg)
            .border_b_1()
            .border_color(bar_border)
            .flex()
            .items_center()
            .gap(px(12.0))
            .pl(px(pad))
            .pr(px(10.0))
            // Brand: `.ds-brand`
            .child(
                div()
                    .id("top-brand")
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.92))
                    .on_click(_cx.listener(|this, _, _, cx| {
                        this.navigate(AppTab::TierList, None, None, cx);
                    }))
                    .child(
                        div()
                            .relative()
                            .w(px(25.0))
                            .h(px(22.0))
                            .flex_shrink_0()
                            .child(
                                svg()
                                    .path("diff/brand-mark-base.svg")
                                    .size_full()
                                    .text_color(primary_txt),
                            )
                            .child(
                                svg()
                                    .path("diff/brand-mark-accent.svg")
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .text_color(c(accent)),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(22.0))
                            .line_height(px(22.0))
                            .text_color(primary_txt)
                            .child("diff"),
                    )
                    .child(
                        div()
                            .ml(px(2.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(white_a(0.045))
                            .border_1()
                            .border_color(bar_border)
                            .font_family(FONT_MONO)
                            .text_size(px(10.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(if is_patyna {
                                secondary_txt
                            } else {
                                c(TEXT_LOW)
                            })
                            .child(patch),
                    ),
            )
            // Navigation `.ds-nav`
            .child(
                div()
                    .ml(px(10.0))
                    .h_full()
                    .flex()
                    .items_stretch()
                    .gap(px(4.0))
                    .children(nav_tabs.into_iter().enumerate().map(
                        |(idx, (tab, label, icon_path, has_led, led_state))| {
                            let active = cur.tab == tab;
                            div()
                                .id(("top-nav-tab", idx))
                                .relative()
                                .h_full()
                                .px(px(14.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .font_family(FONT_SANS)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_size(px(13.0))
                                .whitespace_nowrap()
                                .when(active, |el| {
                                    el.text_color(c(accent)).bg(linear_gradient(
                                        180.0,
                                        linear_color_stop(c_alpha(accent, 0.0), 0.0),
                                        linear_color_stop(c_alpha(accent, 0.10), 1.0),
                                    ))
                                })
                                .when(!active, |el| {
                                    el.text_color(secondary_txt).hover(move |s| {
                                        s.text_color(primary_txt).bg(white_a(0.045))
                                    })
                                })
                                .on_click(_cx.listener(move |this, _, _, cx| {
                                    this.navigate(tab, None, None, cx);
                                }))
                                .child(svg().path(icon_path).size(px(16.0)).text_color(if active {
                                    c(accent)
                                } else {
                                    secondary_txt
                                }))
                                .child(div().child(label))
                                .when(has_led, |el| el.child(led_dot(led_state, true)))
                                .when(active, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .bottom(px(-1.0))
                                            .left(px(6.0))
                                            .right(px(6.0))
                                            .h(px(2.0))
                                            .rounded(px(2.0))
                                            .bg(c(accent)),
                                    )
                                })
                        },
                    )),
            )
            // Draggable spacer
            .child(
                div()
                    .flex_1()
                    .min_w(px(8.0))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            // Search quick trigger `.ds-quick`
            .child(
                div()
                    .id("top-cmd-k")
                    .h(px(32.0))
                    .w(px((vp_w * 0.22).clamp(190.0, 300.0)))
                    .pl(px(11.0))
                    .pr(px(8.0))
                    .rounded(px(8.0))
                    .bg(quick_bg)
                    .border_1()
                    .border_color(bar_border)
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(move |s| s.bg(quick_hover).border_color(white_a(0.18)))
                    .on_click(_cx.listener(|this, _, window, cx| {
                        this.open_palette(PaletteMode::Find, window, cx);
                    }))
                    .child(
                        svg()
                            .path("diff/icon-search.svg")
                            .size(px(14.0))
                            .text_color(if is_patyna {
                                secondary_txt
                            } else {
                                c(0x9999a4)
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(if is_patyna {
                                secondary_txt
                            } else {
                                c(0x9999a4)
                            })
                            .child("Search champions"),
                    )
                    .child(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(if is_patyna { bar_border } else { white_a(0.11) })
                            .bg(white_a(0.03))
                            .font_family(FONT_MONO)
                            .text_size(px(10.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(secondary_txt)
                            .child("Ctrl K"),
                    ),
            )
            .when_some(update_badge, |el, ver| {
                el.child(
                    div()
                        .id("top-update-pill")
                        .h(px(30.0))
                        .px(px(10.0))
                        .rounded(px(6.0))
                        .bg(c_alpha(ACCENT_EMERALD, 0.15))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .text_size(px(11.5))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(0x86efac))
                        .hover(|s| s.bg(c_alpha(ACCENT_EMERALD, 0.25)))
                        .on_click(_cx.listener(|this, _, _, cx| {
                            this.navigate(AppTab::Settings, None, None, cx);
                        }))
                        .child(
                            svg()
                                .path("diff/icon-refresh.svg")
                                .size(px(12.0))
                                .text_color(c(0x86efac)),
                        )
                        .child(ver),
                )
            })
            // HUD display trigger `.ds-overlay-btn`
            .child(
                div()
                    .id("top-hud-btn")
                    .h(px(30.0))
                    .px(px(10.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .font_family(FONT_SANS)
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(12.0))
                    .when(hud_running, |el| {
                        el.bg(c_alpha(ACCENT_EMERALD, 0.11))
                            .text_color(c(0x86efac))
                            .hover(|s| s.bg(c_alpha(ACCENT_EMERALD, 0.18)))
                    })
                    .when(!hud_running, |el| {
                        el.text_color(c(0xd4d4d8))
                            .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                    })
                    .on_click(_cx.listener(|this, _, _, cx| {
                        this.active_dialog = if this.active_dialog == Some(ActiveDialog::Hud) {
                            None
                        } else {
                            Some(ActiveDialog::Hud)
                        };
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path("diff/icon-layers.svg")
                            .size(px(16.0))
                            .text_color(if hud_running {
                                c(0x86efac)
                            } else {
                                c(0xd4d4d8)
                            }),
                    )
                    .child("HUD")
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(12.0))
                            .text_color(c(TEXT_SECONDARY)),
                    ),
            )
            // Native window controls `.ds-window-btns`
            .child(
                div()
                    .relative()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .pl(px(11.0))
                    .child(
                        div()
                            .absolute()
                            .left(px(0.0))
                            .top(px(11.0))
                            .bottom(px(11.0))
                            .w(px(1.0))
                            .bg(border_line()),
                    )
                    .child(
                        div()
                            .id("win-min")
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .window_control_area(WindowControlArea::Min)
                            .hover(|s| s.bg(white_a(0.07)))
                            .child(
                                svg()
                                    .path("diff/icon-minus.svg")
                                    .size(px(14.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            ),
                    )
                    .child(
                        div()
                            .id("win-max")
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .window_control_area(WindowControlArea::Max)
                            .hover(|s| s.bg(white_a(0.07)))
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
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded(px(6.0))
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
            )
            .into_any_element()
    }

    pub fn render_draft_banner(&self, cx: &mut Context<Self>) -> AnyElement {
        let accent = ACCENT_GOLD;
        if let Some(draft) = self.snapshot.draft.as_ref() {
            let local_champ = draft.local_champion;
            let local_info = local_champ.and_then(|id| self.catalog.champions.get(&id).cloned());
            let cname = local_info.as_ref().map(|c| c.name.clone());
            let mode_str = mode_label(draft.mode);
            let cmode = draft.mode;
            let bench: Vec<_> = draft.bench_champions.iter().copied().take(7).collect();

            return div()
                .min_h(px(36.0))
                .w_full()
                .flex_shrink_0()
                .py(px(4.0))
                .px(px(26.0))
                .bg(c_alpha(accent, 0.10))
                .border_b_1()
                .border_color(c_alpha(accent, 0.24))
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(12.0))
                .text_color(c(accent))
                // Champ Select button
                .child(
                    div()
                        .id("banner-draft-main")
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .hover(|s| s.text_decoration_1())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(AppTab::Draft, None, None, cx);
                        }))
                        .when_some(local_info.as_ref(), |el, ch| {
                            el.child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&ch.icon_url),
                                &ch.name,
                                20.0,
                                4.0,
                                white_a(0.2),
                                true,
                                true,
                            ))
                        })
                        .when(local_info.is_none(), |el| {
                            el.child(
                                svg()
                                    .path("diff/icon-gamepad.svg")
                                    .size(px(16.0))
                                    .text_color(c(accent)),
                            )
                        })
                        .child("Champ Select"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(TEXT_SECONDARY))
                        .child(match &cname {
                            Some(n) => format!("{n} · {mode_str}"),
                            None => mode_str.to_string(),
                        }),
                )
                .when_some(draft.win_probability, |el, wp| {
                    let wp_col = if wp >= 50.0 {
                        c(ACCENT_EMERALD)
                    } else {
                        c(ACCENT_RED)
                    };
                    el.child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(11.5))
                            .text_color(c(TEXT_SECONDARY))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child("Win Prob")
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(wp_col)
                                    .child(fmt_pct(wp)),
                            ),
                    )
                })
                .when_some(draft.ally_damage.as_ref(), |el, dmg| {
                    el.child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_LOW))
                            .child(format!(
                                "AD {:.0}% / AP {:.0}%",
                                dmg.physical_pct, dmg.magic_pct
                            )),
                    )
                })
                .when(!bench.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_LOW))
                                    .child("Bench"),
                            )
                            .children(bench.into_iter().map(|bid| {
                                let bname = self.catalog.champion_name(bid);
                                let bicon = self.catalog.champion_icon(bid);
                                div()
                                    .id(("banner-bench", bid.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_champion(bid, None, Some(cmode), cx);
                                    }))
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        bicon,
                                        &bname,
                                        20.0,
                                        3.0,
                                        white_a(0.15),
                                        true,
                                        true,
                                    ))
                            })),
                    )
                })
                .child(div().flex_1())
                .when_some(local_champ, |el, cid| {
                    let label = format!("{} Build", self.catalog.champion_name(cid));
                    let dmode = draft.mode;
                    el.child(
                        div()
                            .id("banner-open-build")
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .cursor_pointer()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(TEXT_PRIMARY))
                            .hover(|s| s.text_color(c(0xffffff)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_champion(cid, None, Some(dmode), cx);
                            }))
                            .child(label)
                            .child(
                                svg()
                                    .path("diff/icon-chevron-right.svg")
                                    .size(px(14.0))
                                    .text_color(c(TEXT_PRIMARY)),
                            ),
                    )
                })
                .child(
                    div()
                        .id("banner-open-draft")
                        .ml(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(AppTab::Draft, None, None, cx);
                        }))
                        .child("Draft")
                        .child(
                            svg()
                                .path("diff/icon-chevron-right.svg")
                                .size(px(14.0))
                                .text_color(c(accent)),
                        ),
                )
                .into_any_element();
        }

        if let Some(lg) = self.snapshot.live_game.as_ref() {
            let champ = self.catalog.champions.get(&lg.champion_id).cloned();
            let total_secs = lg.game_time_secs.max(0.0) as u32;
            let mins = total_secs / 60;
            let secs = total_secs % 60;
            let mode_str = mode_label(lg.mode);
            let cname = champ.as_ref().map(|c| c.name.clone());
            let lmode = lg.mode;
            let champion_id = lg.champion_id;

            return div()
                .min_h(px(36.0))
                .w_full()
                .flex_shrink_0()
                .py(px(4.0))
                .px(px(26.0))
                .bg(c_alpha(accent, 0.10))
                .border_b_1()
                .border_color(c_alpha(accent, 0.24))
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(12.0))
                .text_color(c(accent))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .when_some(champ.as_ref(), |el, ch| {
                            el.child(game_icon(
                                &self.image_cache,
                                &self.rt,
                                Some(&ch.icon_url),
                                &ch.name,
                                20.0,
                                4.0,
                                white_a(0.2),
                                true,
                                true,
                            ))
                        })
                        .when(champ.is_none(), |el| {
                            el.child(
                                svg()
                                    .path("diff/icon-gamepad.svg")
                                    .size(px(16.0))
                                    .text_color(c(accent)),
                            )
                        })
                        .child("In Game"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(TEXT_SECONDARY))
                        .child(match &cname {
                            Some(n) => format!("{n} · {mode_str}"),
                            None => mode_str.to_string(),
                        }),
                )
                .child(
                    div()
                        .font_family(FONT_MONO)
                        .text_size(px(11.5))
                        .text_color(c(TEXT_SECONDARY))
                        .child(format!("{mins}:{secs:02} · Lv {}", lg.level)),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .id("banner-ingame-build")
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c(TEXT_PRIMARY))
                        .hover(|s| s.text_color(c(0xffffff)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_champion(champion_id, None, Some(lmode), cx);
                        }))
                        .child("Build")
                        .child(
                            svg()
                                .path("diff/icon-chevron-right.svg")
                                .size(px(14.0))
                                .text_color(c(TEXT_PRIMARY)),
                        ),
                )
                .when(
                    matches!(
                        lmode,
                        diff_types::GameMode::AramMayhem | diff_types::GameMode::Arena
                    ),
                    |el| {
                        el.child(
                            div()
                                .id("banner-ingame-augments")
                                .ml(px(12.0))
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c(accent))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(AppTab::Augments, None, None, cx);
                                }))
                                .child("Augments")
                                .child(
                                    svg()
                                        .path("diff/icon-chevron-right.svg")
                                        .size(px(14.0))
                                        .text_color(c(accent)),
                                ),
                        )
                    },
                )
                .into_any_element();
        }

        div().into_any_element()
    }

    pub fn render_bottom_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let lcu_connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let (led_state, client_label) = match self.snapshot.phase {
            AppPhase::InGame => ("ingame", "In Game"),
            AppPhase::ChampSelect => ("live", "Champ Select"),
            _ => {
                if lcu_connected {
                    ("connected", "Connected")
                } else {
                    ("offline", "Offline")
                }
            }
        };

        let pinned: Vec<_> = self
            .config
            .favorite_champions
            .iter()
            .copied()
            .take(12)
            .collect();
        let pinned_empty = pinned.is_empty();
        let settings_active = self.nav.current().tab == AppTab::Settings;
        let cur_tab = self.nav.current().tab;
        let cur_champ = self.nav.current().champion_id;
        let is_patyna = matches!(cur_tab, AppTab::TierList | AppTab::Champion | AppTab::Draft);
        let bar_bg = if is_patyna {
            c(PATYNA_COAL)
        } else {
            c(SURFACE_1)
        };
        let bar_border = if is_patyna {
            patyna_border()
        } else {
            border_line()
        };
        let bar_text = if is_patyna {
            c(PATYNA_TEXT_SECONDARY)
        } else {
            c(TEXT_SECONDARY)
        };
        let active_accent = if is_patyna {
            PATYNA_ACCENT
        } else {
            ACCENT_GOLD
        };

        let tool_button = |id: &'static str,
                           label: &'static str,
                           icon: &'static str,
                           active: bool|
         -> gpui::Stateful<gpui::Div> {
            div()
                .id(id)
                .h(px(30.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .flex()
                .items_center()
                .gap(px(7.0))
                .cursor_pointer()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .whitespace_nowrap()
                .when(active, |el| {
                    el.text_color(c(active_accent))
                        .bg(c_alpha(active_accent, 0.10))
                })
                .when(!active, |el| {
                    el.text_color(bar_text)
                        .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                })
                .child(svg().path(icon).size(px(14.0)).text_color(if active {
                    c(active_accent)
                } else {
                    bar_text
                }))
                .child(label)
        };

        div()
            .h(px(48.0))
            .w_full()
            .flex_shrink_0()
            .bg(bar_bg)
            .border_t_1()
            .border_color(bar_border)
            .px(px(26.0))
            .flex()
            .items_center()
            .gap(px(16.0))
            .font_family(FONT_SANS)
            .text_size(px(12.0))
            .text_color(bar_text)
            // Client status button `.ds-client-btn`
            .child(
                div()
                    .id("bottom-client-btn")
                    .h(px(30.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(c(TEXT_SECONDARY))
                    .hover(|s| s.bg(white_a(0.06)).text_color(c(0xffffff)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.active_dialog = if this.active_dialog == Some(ActiveDialog::Client) {
                            None
                        } else {
                            Some(ActiveDialog::Client)
                        };
                        cx.notify();
                    }))
                    .child(led_dot(led_state, false))
                    .child(client_label)
                    .child(
                        svg()
                            .path("diff/icon-chevrons.svg")
                            .size(px(14.0))
                            .text_color(c(0x71717a)),
                    ),
            )
            // Pinned champions strip `.ds-pins`
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .pl(px(16.0))
                    .border_l_1()
                    .border_color(white_a(0.135))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .flex_shrink_0()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(10.0))
                            .text_color(c(TEXT_LOW))
                            .child("PINNED")
                            .child(
                                div()
                                    .id("bottom-pin-add")
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(white_a(0.08)))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_palette(PaletteMode::Pin, window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-plus.svg")
                                            .size(px(14.0))
                                            .text_color(c(TEXT_SECONDARY)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .children(pinned.into_iter().enumerate().map(|(i, cid)| {
                                let name = self.catalog.champion_name(cid);
                                let icon = self.catalog.champion_icon(cid);
                                let picked = cur_tab == AppTab::Champion && cur_champ == cid;
                                div()
                                    .id(("bottom-pin", i))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.open_champion(cid, None, None, cx);
                                    }))
                                    .child(game_icon(
                                        &self.image_cache,
                                        &self.rt,
                                        icon,
                                        &name,
                                        28.0,
                                        7.0,
                                        if picked {
                                            c(active_accent)
                                        } else {
                                            white_a(0.135)
                                        },
                                        true,
                                        true,
                                    ))
                            }))
                            .when(pinned_empty, |el| {
                                el.child(
                                    div()
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .text_size(px(11.0))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(c(0x71717a))
                                        .child("Pin favorites with +"),
                                )
                            }),
                    ),
            )
            .child(div().flex_1())
            // Right utility tools `.ds-bottom-tools`
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        tool_button(
                            "bottom-shortcuts-btn",
                            "Shortcuts",
                            "diff/icon-keyboard.svg",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_dialog = Some(ActiveDialog::Shortcuts);
                            cx.notify();
                        })),
                    )
                    .child(
                        tool_button(
                            "bottom-feedback-btn",
                            "Feedback",
                            "diff/icon-message.svg",
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.feedback.error = None;
                            this.feedback.sent = false;
                            this.active_dialog = Some(ActiveDialog::Feedback);
                            cx.notify();
                        })),
                    )
                    .child(
                        tool_button(
                            "bottom-settings-btn",
                            "Settings",
                            "diff/icon-settings.svg",
                            settings_active,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(AppTab::Settings, None, None, cx);
                        })),
                    ),
            )
            .into_any_element()
    }
}
