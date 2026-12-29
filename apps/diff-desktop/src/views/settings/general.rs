use super::*;

impl DiffDesktopShell {
    pub(super) fn render_settings_general(&self, cx: &mut Context<Self>) -> AnyElement {
        let auto_runes = self.config.auto_import_runes;
        let auto_spells = self.config.auto_import_spells;
        let auto_build = self.config.auto_import_build;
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
            UpdateStatus::Checking => "Checking GitHub Releases for updatesâ€¦".into(),
            UpdateStatus::UpToDate => "You are running the latest version.".into(),
            UpdateStatus::Available { version, .. } => {
                format!("Update v{version} is available and ready to install.")
            }
            UpdateStatus::Downloading { version, progress } => {
                format!("Downloading update v{version} ({progress}%)â€¦")
            }
            UpdateStatus::Installing { version } => {
                format!("Installing v{version} and restartingâ€¦")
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
                                            .child("Auto-import ARAM Mayhem builds on lock-in"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .line_height(px(17.0))
                                            .text_color(c(TEXT_LOW))
                                            .child(
                                                "Import aramhex items, runes and summoner spells automatically when your ARAM Mayhem champion is locked in.",
                                            ),
                                    ),
                            )
                            .child(
                                toggle_switch(auto_build)
                                    .id("toggle-auto-build")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let mut next = this.config.clone();
                                        next.auto_import_build = !next.auto_import_build;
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
                                        UpdateStatus::Checking => "Checkingâ€¦".to_string(),
                                        UpdateStatus::Available {
                                            download_url: Some(_),
                                            ..
                                        } => "Install & Restart".to_string(),
                                        UpdateStatus::Downloading { progress, .. } => {
                                            format!("Downloadingâ€¦ {progress}%")
                                        }
                                        UpdateStatus::Installing { .. } => "Installingâ€¦".to_string(),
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
}
