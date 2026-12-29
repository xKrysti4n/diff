//! Stage 2.4: Settings screen — 1:1 port of `SettingsView.tsx` + `.ds-mast` / `.ds-sheet`:
//! General (Client automation toggles, Default queue, Keyboard shortcuts, App updates),
//! Overlay HUD (launch/lock/stop + hotkeys) and Data & LCU (LCU status, mock/replay fixtures,
//! cache status/refresh, remote meta server & Discord webhook persistence).

use diff_types::{AppPhase, GameMode};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_RED, ACCENT_SKY, FONT_DISPLAY, FONT_MONO, FONT_SANS,
    SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, border_high, border_line, c, c_alpha, stat_box, toggle_switch, view_masthead,
    white_a,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, MouseButton, SharedString, div, px, svg};
use gpui_component::input::Input;

use crate::data::UpdateStatus;
use crate::models::{ActiveDialog, SettingsSection};
use crate::shell::DiffDesktopShell;

fn section_h2(title: &str) -> AnyElement {
    div()
        .font_family(FONT_DISPLAY)
        .font_weight(gpui::FontWeight::BOLD)
        .text_size(px(16.0))
        .text_color(c(TEXT_PRIMARY))
        .child(title.to_string())
        .into_any_element()
}

fn ds_sets_child(id: SharedString, label: &str, active: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .h(px(27.0))
        .px(px(11.0))
        .rounded(px(5.0))
        .cursor_pointer()
        .flex()
        .items_center()
        .font_family(FONT_SANS)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(12.0))
        .when(active, |el| {
            el.bg(c(SURFACE_3))
                .text_color(c(TEXT_PRIMARY))
                .border_1()
                .border_color(border_line())
        })
        .when(!active, |el| {
            el.text_color(c(TEXT_SECONDARY))
                .hover(|s| s.text_color(c(0xffffff)))
        })
        .child(label.to_string())
}

fn ds_sets_container() -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(2.0))
        .p(px(3.0))
        .rounded(px(8.0))
        .bg(c(SURFACE_1))
        .border_1()
        .border_color(border_line())
}

fn mini_button_base() -> gpui::Div {
    div()
        .h(px(33.0))
        .px(px(11.0))
        .rounded(px(7.0))
        .bg(c(SURFACE_2))
        .border_1()
        .border_color(border_high())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .font_family(FONT_SANS)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(12.0))
        .text_color(c(TEXT_PRIMARY))
        .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.22)))
}

impl DiffDesktopShell {
    pub fn render_settings_screen(&self, vp_w: f32, cx: &mut Context<Self>) -> AnyElement {
        let rift_img = self.scene.rift.clone();
        let active_sec = self.settings_section;

        let tabs = ds_sets_container().children(
            [
                (SettingsSection::General, "General"),
                (SettingsSection::Overlay, "Overlay HUD"),
                (SettingsSection::Developer, "Data & LCU"),
            ]
            .into_iter()
            .map(|(sec, label)| {
                let active = active_sec == sec;
                ds_sets_child(SharedString::from(format!("settings-tab-{label}")), label, active)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_section = sec;
                        cx.notify();
                    }))
            }),
        );

        let body: AnyElement = match active_sec {
            SettingsSection::General => self.render_settings_general(cx),
            SettingsSection::Overlay => self.render_settings_overlay(cx),
            SettingsSection::Developer => self.render_settings_developer(cx),
        };

        let pad = (vp_w * 0.02).clamp(16.0, 26.0);

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .child(view_masthead(
                "Settings",
                None,
                rift_img,
                vp_w,
                vec![tabs.into_any_element()],
            ))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("settings-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.settings_scroll)
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(900.0))
                                    .mx_auto()
                                    .px(px(pad))
                                    .pt(px(18.0))
                                    .pb(px(28.0))
                                    .child(body),
                            ),
                    )
                    .child(gpui_component::scroll::Scrollbar::vertical(&self.settings_scroll)),
            )
            .into_any_element()
    }

    fn render_settings_general(&self, cx: &mut Context<Self>) -> AnyElement {
        let auto_runes = self.config.auto_import_runes;
        let auto_spells = self.config.auto_import_spells;
        let close_ui_in_game = self.config.close_ui_in_game;
        let minimize_to_tray = self.config.minimize_to_tray;
        let auto_update = self.config.auto_update;
        let default_mode = self.config.preferred_mode;

        let queue_pills = ds_sets_container().children(
            [
                (GameMode::RankedSolo, "Ranked Solo"),
                (GameMode::AramMayhem, "ARAM Mayhem"),
                (GameMode::Aram, "ARAM"),
                (GameMode::Arena, "Arena"),
            ]
            .into_iter()
            .map(|(gm, label)| {
                let active = default_mode == gm;
                ds_sets_child(
                    SharedString::from(format!("settings-queue-{label}")),
                    label,
                    active,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut next = this.config.clone();
                    next.preferred_mode = gm;
                    this.update_user_config(next, cx);
                }))
            }),
        );

        let update_text: String = match &self.update_state.status {
            UpdateStatus::Idle => "Checks GitHub Releases automatically on startup.".into(),
            UpdateStatus::Checking => "Checking GitHub Releases for updates…".into(),
            UpdateStatus::UpToDate => "You are running the latest version.".into(),
            UpdateStatus::Available { version, .. } => {
                format!("Update v{version} is available and ready to install.")
            }
            UpdateStatus::Downloading { version, progress } => {
                format!("Downloading update v{version} ({progress}%)…")
            }
            UpdateStatus::Installing { version } => {
                format!("Installing v{version} and restarting…")
            }
            UpdateStatus::Error(err) => err.clone(),
        };
        let update_busy = matches!(
            self.update_state.status,
            UpdateStatus::Checking
                | UpdateStatus::Downloading { .. }
                | UpdateStatus::Installing { .. }
        );
        let can_install_now = matches!(
            &self.update_state.status,
            UpdateStatus::Available {
                download_url: Some(_),
                ..
            }
        );

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .mt(px(4.0))
                    .mb(px(10.0))
                    .child(section_h2("Client automation")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .py(px(14.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Auto-import runes on lock-in"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child(
                                                "Push optimal runes to the League Client automatically when locking in.",
                                            ),
                                    ),
                            )
                            .child(
                                toggle_switch(auto_runes)
                                    .id("toggle-auto-runes")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.auto_import_runes = !next.auto_import_runes;
                                        this.update_user_config(next, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Auto-import summoner spells"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child("Assign recommended summoner spells in Champ Select."),
                                    ),
                            )
                            .child(
                                toggle_switch(auto_spells)
                                    .id("toggle-auto-spells")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.auto_import_spells = !next.auto_import_spells;
                                        this.update_user_config(next, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Close desktop window during match"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child(
                                                "Free desktop RAM when entering a match; diff-service and overlay stay active and reopen the window afterwards.",
                                            ),
                                    ),
                            )
                            .child(
                                toggle_switch(close_ui_in_game)
                                    .id("toggle-close-ui-in-game")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.close_ui_in_game = !next.close_ui_in_game;
                                        this.update_user_config(next, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Minimize to system tray"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child("Keep diff running in the tray when minimized or closed."),
                                    ),
                            )
                            .child(
                                toggle_switch(minimize_to_tray)
                                    .id("toggle-minimize-to-tray")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.minimize_to_tray = !next.minimize_to_tray;
                                        this.update_user_config(next, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Default queue"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child("Queue selected when launching diff."),
                                    ),
                            )
                            .child(queue_pills),
                    )
                    .child(
                        div()
                            .id("settings-shortcuts-row")
                            .w_full()
                            .py(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .hover(|s| s.text_color(c(0xffffff)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.active_dialog = Some(ActiveDialog::Shortcuts);
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Keyboard shortcuts"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child("View all navigation and search hotkeys."),
                                    ),
                            )
                            .child(
                                svg()
                                    .path("diff/icon-keyboard.svg")
                                    .size(px(16.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            ),
                    ),
            )
            // App updates section
            .child(
                div()
                    .mt(px(20.0))
                    .mb(px(10.0))
                    .child(section_h2("App updates")),
            )
            .child(
                div()
                    .rounded(px(12.0))
                    .border_1()
                    .border_color(white_a(0.08))
                    .bg(c(SURFACE_1))
                    .p(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(c(TEXT_PRIMARY))
                                                    .child("Current version"),
                                            )
                                            .child(
                                                div()
                                                    .px(px(8.0))
                                                    .py(px(3.0))
                                                    .rounded(px(5.0))
                                                    .bg(white_a(0.04))
                                                    .border_1()
                                                    .border_color(border_line())
                                                    .font_family(FONT_MONO)
                                                    .text_size(px(11.0))
                                                    .text_color(c(TEXT_SECONDARY))
                                                    .child(format!(
                                                        "v{}",
                                                        self.update_state.current_version
                                                    )),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .mt(px(4.0))
                                            .text_size(px(12.0))
                                            .text_color(c(TEXT_LOW))
                                            .child(update_text),
                                    ),
                            )
                            .child(
                                mini_button_base()
                                    .id("settings-check-updates")
                                    .when(update_busy, |el| el.opacity(0.6))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if update_busy {
                                            return;
                                        }
                                        if can_install_now {
                                            this.download_and_install_update(cx);
                                        } else {
                                            this.check_for_updates(cx);
                                        }
                                    }))
                                    .child(
                                        svg()
                                            .path("diff/icon-refresh.svg")
                                            .size(px(14.0))
                                            .text_color(c(TEXT_PRIMARY)),
                                    )
                                    .child(match &self.update_state.status {
                                        UpdateStatus::Checking => "Checking…".to_string(),
                                        UpdateStatus::Available {
                                            download_url: Some(_),
                                            ..
                                        } => "Install & Restart".to_string(),
                                        UpdateStatus::Downloading { progress, .. } => {
                                            format!("Downloading… {progress}%")
                                        }
                                        UpdateStatus::Installing { .. } => "Installing…".to_string(),
                                        _ => "Check for updates".to_string(),
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(14.0))
                            .pt(px(14.0))
                            .border_t_1()
                            .border_color(white_a(0.055))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child("Auto-update on startup"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child("Automatically download and install new releases when diff launches."),
                                    ),
                            )
                            .child(
                                toggle_switch(auto_update)
                                    .id("toggle-auto-update")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.auto_update = !next.auto_update;
                                        this.update_user_config(next, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_settings_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let running = self.overlay_running;

        let hotkeys = [
            ("Show Overlay", "Hold TAB"),
            ("Pin / Unpin HUD", "Ctrl + Shift + D"),
            ("Toggle Click-Through", "Ctrl + Shift + L"),
            ("Focus Augment Search", "Ctrl + Shift + A"),
        ];

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .mt(px(4.0))
                    .mb(px(10.0))
                    .child(section_h2("In-game overlay")),
            )
            .child(
                div()
                    .py(px(14.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("DX12 Overlay HUD"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .line_height(px(17.0))
                                    .text_color(c(TEXT_LOW))
                                    .child(
                                        "Transparent in-game overlay for live builds and augment picks.",
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(!running, |el| {
                                el.child(
                                    div()
                                        .id("settings-hud-launch")
                                        .h(px(33.0))
                                        .px(px(13.0))
                                        .rounded(px(7.0))
                                        .bg(c(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_size(px(12.0))
                                        .text_color(c(SURFACE_0))
                                        .hover(|s| s.bg(c(0xffffff)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.launch_overlay(cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("diff/icon-layers.svg")
                                                .size(px(14.0))
                                                .text_color(c(SURFACE_0)),
                                        )
                                        .child("Launch HUD"),
                                )
                            })
                            .when(running, |el| {
                                el.child(
                                    mini_button_base()
                                        .id("settings-hud-lock")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_overlay_lock(cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("diff/icon-lock.svg")
                                                .size(px(14.0))
                                                .text_color(c(TEXT_PRIMARY)),
                                        )
                                        .child("Toggle lock"),
                                )
                                .child(
                                    div()
                                        .id("settings-hud-stop")
                                        .h(px(33.0))
                                        .px(px(12.0))
                                        .rounded(px(7.0))
                                        .border_1()
                                        .border_color(c_alpha(ACCENT_RED, 0.30))
                                        .bg(c_alpha(ACCENT_RED, 0.10))
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(12.0))
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c(ACCENT_RED))
                                        .hover(|s| s.bg(c_alpha(ACCENT_RED, 0.20)))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.stop_overlay(cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("diff/icon-square.svg")
                                                .size(px(14.0))
                                                .text_color(c(ACCENT_RED)),
                                        )
                                        .child("Stop"),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .mt(px(20.0))
                    .mb(px(10.0))
                    .child(section_h2("Overlay hotkeys")),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap(px(8.0))
                    .children(hotkeys.into_iter().map(|(label, keys)| {
                        div()
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.08))
                            .bg(c(SURFACE_1))
                            .px(px(14.0))
                            .py(px(10.0))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.0))
                            .child(
                                div()
                                    .text_color(c(0xd4d4d8))
                                    .child(label),
                            )
                            .child(
                                div()
                                    .px(px(5.0))
                                    .py(px(1.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(white_a(0.11))
                                    .bg(white_a(0.03))
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_size(px(10.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child(keys),
                            )
                    })),
            )
            .into_any_element()
    }

    fn render_settings_developer(&self, cx: &mut Context<Self>) -> AnyElement {
        let lcu_connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let lcu_port = self
            .lcu_status
            .as_ref()
            .and_then(|s| s.port)
            .map(|p| format!(":{p}"))
            .unwrap_or_else(|| "—".into());
        let phase_str: String = match self
            .lcu_status
            .as_ref()
            .map(|s| s.phase)
            .unwrap_or(AppPhase::Disconnected)
        {
            AppPhase::Disconnected => "disconnected",
            AppPhase::Lobby => "lobby",
            AppPhase::ChampSelect => "champSelect",
            AppPhase::InGame => "inGame",
        }
        .into();

        let patch = self
            .cache_status
            .as_ref()
            .map(|c| c.patch.clone())
            .unwrap_or_else(|| self.catalog.patch.clone());
        let champ_cnt = self
            .cache_status
            .as_ref()
            .map(|c| c.champions_count)
            .unwrap_or(self.catalog.champion_list.len() as u32);
        let item_cnt = self
            .cache_status
            .as_ref()
            .map(|c| c.items_count)
            .unwrap_or(self.catalog.items.len() as u32);
        let aug_cnt = self
            .cache_status
            .as_ref()
            .map(|c| c.augments_count)
            .unwrap_or(self.catalog.augments.len() as u32);

        let mock_mode = self.config.mock_mode;
        let refreshing = self.settings_refreshing;
        let recording = self.settings_recording;

        let fixture_rows: Vec<AnyElement> = self
            .fixtures
            .iter()
            .enumerate()
            .map(|(i, fx)| {
                let fx_id = fx.id.clone();
                let fx_name = fx.name.clone();
                let fx_meta = format!("{} · {:?}", crate::data::mode_label(fx.mode), fx.phase);
                div()
                    .id(("fixture-row", i))
                    .px(px(14.0))
                    .py(px(10.0))
                    .when(i > 0, |el| {
                        el.border_t_1().border_color(white_a(0.055))
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .text_size(px(12.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(fx_name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_LOW))
                                    .child(fx_meta),
                            ),
                    )
                    .child(
                        div()
                            .id(("fixture-replay", i))
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(7.0))
                            .bg(c(SURFACE_2))
                            .border_1()
                            .border_color(border_high())
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(11.0))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(c(TEXT_PRIMARY))
                            .hover(|s| s.bg(c(SURFACE_3)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.replay_fixture(fx_id.clone(), cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-play.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_PRIMARY)),
                            )
                            .child("Replay"),
                    )
                    .into_any_element()
            })
            .collect();

        let input_box = || {
            div()
                .h(px(34.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        };

        div()
            .flex()
            .flex_col()
            // League Client (LCU) & Fixtures
            .child(
                div()
                    .mt(px(4.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_h2("League Client (LCU) & Fixtures"))
                    .child(
                        mini_button_base()
                            .id("settings-check-lcu")
                            .h(px(32.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_lcu_status(cx);
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-refresh.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_PRIMARY)),
                            )
                            .child("Check LCU"),
                    ),
            )
            .child(
                div()
                    .mt(px(10.0))
                    .grid()
                    .grid_cols(3)
                    .gap(px(10.0))
                    .child(stat_box("Status", if lcu_connected { "Connected" } else { "Waiting" }))
                    .child(stat_box("Port", lcu_port))
                    .child(stat_box("Phase", phase_str)),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .py(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("Mock / Replay Mode"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .line_height(px(17.0))
                                    .text_color(c(TEXT_LOW))
                                    .child(
                                        "Show mock scenario switcher inside the League Client dialog in the bottom bar.",
                                    ),
                            ),
                    )
                    .child(
                        toggle_switch(mock_mode)
                            .id("toggle-mock-mode")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let mut next = this.config.clone();
                                next.mock_mode = !next.mock_mode;
                                this.update_user_config(next, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        input_box()
                            .flex_1()
                            .h(px(34.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .border_1()
                            .border_color(white_a(0.09))
                            .bg(c(SURFACE_1))
                            .flex()
                            .items_center()
                            .child(
                                Input::new(&self.settings_fixture_input)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .h(px(26.0)),
                            ),
                    )
                    .child(
                        mini_button_base()
                            .id("settings-record-fixture")
                            .when(recording || !lcu_connected, |el| el.opacity(0.45))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.settings_recording && this.lcu_status.as_ref().is_some_and(|s| s.connected) {
                                    this.record_fixture(cx);
                                }
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-circle-dot.svg")
                                    .size(px(14.0))
                                    .text_color(c(ACCENT_RED)),
                            )
                            .child(if recording { "Recording..." } else { "Record" }),
                    ),
            )
            .when(!fixture_rows.is_empty(), |el| {
                el.child(
                    div()
                        .mt(px(12.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(white_a(0.08))
                        .bg(c(SURFACE_1))
                        .flex()
                        .flex_col()
                        .children(fixture_rows),
                )
            })
            // Static Data & Meta Server
            .child(
                div()
                    .mt(px(24.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_h2("Static Data & Meta Server"))
                    .child(
                        mini_button_base()
                            .id("settings-refresh-cache")
                            .h(px(32.0))
                            .when(refreshing, |el| el.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.settings_refreshing {
                                    this.refresh_cache(cx);
                                }
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-refresh.svg")
                                    .size(px(12.0))
                                    .text_color(c(TEXT_PRIMARY)),
                            )
                            .child(if refreshing {
                                "Refreshing..."
                            } else {
                                "Refresh Cache"
                            }),
                    ),
            )
            .child(
                div()
                    .mt(px(12.0))
                    .grid()
                    .grid_cols(4)
                    .gap(px(10.0))
                    .child(stat_box("Patch", patch))
                    .child(stat_box("Champions", champ_cnt.to_string()))
                    .child(stat_box("Items", item_cnt.to_string()))
                    .child(stat_box("Augments", aug_cnt.to_string())),
            )
            .child(
                div()
                    .mt(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(0xe4e4e7))
                                    .child("Remote Meta Server URL (diff-server)"),
                            )
                            .child(
                                input_box()
                                    .h(px(34.0))
                                    .px(px(12.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(white_a(0.09))
                                    .bg(c(SURFACE_1))
                                    .flex()
                                    .items_center()
                                    .child(
                                        Input::new(&self.settings_meta_url_input)
                                            .appearance(false)
                                            .bordered(false)
                                            .focus_bordered(false)
                                            .h(px(26.0)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(c(0xe4e4e7))
                                    .child("Custom Discord Feedback Webhook (optional)"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_LOW))
                                    .child("Leave empty to use the built-in feedback service."),
                            )
                            .child(
                                input_box()
                                    .h(px(34.0))
                                    .px(px(12.0))
                                    .rounded(px(8.0))
                                    .border_1()
                                    .border_color(white_a(0.09))
                                    .bg(c(SURFACE_1))
                                    .flex()
                                    .items_center()
                                    .child(
                                        Input::new(&self.settings_webhook_input)
                                            .appearance(false)
                                            .bordered(false)
                                            .focus_bordered(false)
                                            .h(px(26.0)),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[allow(dead_code)]
fn phase_label(phase: AppPhase) -> &'static str {
    match phase {
        AppPhase::Disconnected => "disconnected",
        AppPhase::Lobby => "lobby",
        AppPhase::ChampSelect => "champSelect",
        AppPhase::InGame => "inGame",
    }
}
