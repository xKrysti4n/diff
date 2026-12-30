use super::*;

impl DiffDesktopShell {
    pub(super) fn render_settings_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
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

    pub(super) fn render_settings_developer(&self, cx: &mut Context<Self>) -> AnyElement {
        let lcu_connected = self.lcu_status.as_ref().is_some_and(|s| s.connected);
        let lcu_port = self
            .lcu_status
            .as_ref()
            .and_then(|s| s.port)
            .map(|p| format!(":{p}"))
            .unwrap_or_else(|| "â€”".into());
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
                let fx_meta = format!("{} Â· {:?}", crate::data::mode_label(fx.mode), fx.phase);
                div()
                    .id(("fixture-row", i))
                    .px(px(14.0))
                    .py(px(10.0))
                    .when(i > 0, |el| el.border_t_1().border_color(white_a(0.055)))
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
                                    .child("Remote Meta Server URL (defaults to getdiff.pages.dev)"),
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
