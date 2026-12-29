//! Global modal dialogs, Command Palette (Ctrl+K / Pin / Draft Picker / Augment Champion Filter),
//! and Toast notifications.

mod dialogs;
mod palette;

use diff_ui::{
    ACCENT_EMERALD, FONT_DISPLAY, FONT_SANS, SURFACE_1, SURFACE_2, TEXT_PRIMARY, TEXT_SECONDARY,
    black_a, border_high, border_line, c, c_alpha, white_a,
};
use gpui::prelude::*;
use gpui::{AnyElement, BoxShadow, Context, MouseButton, div, point, px, svg};

use crate::models::ActiveDialog;
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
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
