use egui_winit::egui::{self, Align2, RichText};

use crate::state::OverlayState;
use crate::widgets::{OverlayWidget, theme};

pub struct StatusBarWidget;

impl OverlayWidget for StatusBarWidget {
    fn id(&self) -> &'static str {
        "status_bar"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_full_hud() {
            return;
        }
        egui::Window::new("diff_status_pill")
            .title_bar(false)
            .resizable(false)
            .movable(false)
            .anchor(Align2::CENTER_TOP, [0.0, 10.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("diff").strong().color(theme::TEXT_PRIMARY));
                    ui.separator();

                    let (ipc_label, ipc_color) = if state.ipc_connected {
                        ("IPC", theme::EMERALD)
                    } else {
                        ("WAIT", theme::GOLD)
                    };
                    ui.label(
                        RichText::new(ipc_label)
                            .monospace()
                            .size(11.0)
                            .color(ipc_color),
                    );
                    ui.separator();

                    let (lock_label, lock_color) = if state.click_through {
                        ("LOCKED", theme::TEXT_SECONDARY)
                    } else {
                        ("INTERACTIVE", theme::SKY)
                    };
                    ui.label(
                        RichText::new(lock_label)
                            .monospace()
                            .size(11.0)
                            .color(lock_color),
                    );
                    ui.separator();

                    ui.label(
                        RichText::new(
                            "TAB Show · Ctrl+Shift+D Pin · L Lock · A Augments · P Card Pos",
                        )
                        .size(10.5)
                        .color(theme::TEXT_MUTED),
                    );
                });
            });
    }
}
