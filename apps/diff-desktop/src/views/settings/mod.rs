//! Settings screen: General (client automation, default queue, shortcuts, updates),
//! Overlay HUD (launch/lock/stop and hotkeys), and Data & LCU (status, fixtures,
//! cache refresh, remote meta server, and Discord webhook persistence).

mod general;
mod overlay_dev;

use diff_types::{AppPhase, GameMode};
use diff_ui::{
    ACCENT_RED, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3,
    TEXT_LOW, TEXT_PRIMARY, TEXT_SECONDARY, border_high, border_line, c, c_alpha, stat_box,
    toggle_switch, view_masthead, white_a,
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
                ds_sets_child(
                    SharedString::from(format!("settings-tab-{label}")),
                    label,
                    active,
                )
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
                    .child(gpui_component::scroll::Scrollbar::vertical(
                        &self.settings_scroll,
                    )),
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
