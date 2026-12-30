use diff_types::{FeedbackCategory, MockScenario};
use diff_ui::{
    ACCENT_GOLD, ACCENT_RED, ACCENT_SKY, FONT_MONO, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3,
    TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, border_high, border_line, c, c_alpha,
    led_dot,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px, svg};
use gpui_component::input::Input;

use crate::models::AppTab;
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    pub(super) fn render_dialog_hud(&self, cx: &mut Context<Self>) -> AnyElement {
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
                    .child("Open full Overlay HUD settings â†’"),
            )
            .into_any_element()
    }

    pub(super) fn render_dialog_client(&self, cx: &mut Context<Self>) -> AnyElement {
        let connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let port = self
            .lcu_status
            .as_ref()
            .and_then(|s| s.port)
            .map(|p| format!("Port {p}"))
            .unwrap_or_else(|| "Not connected".into());

        let scenarios = [
            (
                MockScenario::Disconnected,
                "Mock Off",
                "Return to live client detection",
            ),
            (
                MockScenario::RankedChampSelect,
                "Ranked Draft",
                "Simulate 5v5 Ranked Champ Select",
            ),
            (
                MockScenario::AramMayhemChampSelect,
                "ARAM Mayhem Draft",
                "Simulate ARAM Mayhem lobby & bench",
            ),
            (
                MockScenario::AramMayhemInGame,
                "ARAM Mayhem In-Game",
                "Simulate live roll with 3 detected augments",
            ),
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
            .when(!self.config.mock_mode, |el| {
                el.child(
                    div()
                        .rounded(px(8.0))
                        .bg(c(SURFACE_2))
                        .border_1()
                        .border_color(border_line())
                        .px(px(12.0))
                        .py(px(10.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_size(px(12.0))
                                        .text_color(c(TEXT_PRIMARY))
                                        .child("Live League Detection Active"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c(TEXT_MUTED))
                                        .child("Start League of Legends or enable Mock Mode to simulate lobbies."),
                                ),
                        )
                        .child(
                            div()
                                .id("dlg-enable-mock-btn")
                                .flex_shrink_0()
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
                                    let mut next = this.config.clone();
                                    next.mock_mode = true;
                                    this.update_user_config(next, cx);
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c(TEXT_PRIMARY))
                                        .child("Enable Mock"),
                                ),
                        ),
                )
            })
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

    pub(super) fn render_dialog_shortcuts(&self) -> AnyElement {
        let pairs = [
            (
                "Ctrl + K",
                "Open Command Palette (search champions & pages)",
            ),
            (
                "Alt + 1 / 2 / 3 / 4",
                "Switch between Tier List, Builds, Draft, Augments",
            ),
            (
                "Alt + â† / â†’",
                "Navigate workspace history back / forward",
            ),
            ("/", "Focus Tier List search or Builds opponent finder"),
            ("1 / 2 / 3", "Switch build variant on Builds view"),
            ("D", "Swap Flash and second summoner spell (D / F)"),
            ("Space", "Hold to compare customized build with original"),
            ("Ctrl + Z / Y", "Undo or redo build customizations"),
            ("Esc", "Close popup, menu, compare view, or clear search"),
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

    pub(super) fn render_dialog_feedback(&self, cx: &mut Context<Self>) -> AnyElement {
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
            .child(div().flex().items_center().gap(px(6.0)).children(
                categories.into_iter().enumerate().map(|(i, (cat, label))| {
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
                }),
            ))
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
                                    .child(if submitting {
                                        "Sending..."
                                    } else {
                                        "Send Feedback"
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }
}
