//! Shared Obsidian Dither GPUI components used across Tier List, Champion, Draft,
//! Augments, Settings, and Global Dialogs.

use std::sync::Arc;

use diff_graphics::{
    ImageLookup, SharedImageCache, dither_rule_image, masthead_dither_grain_image,
};
use gpui::prelude::*;
use gpui::{AnyElement, BoxShadow, Hsla, ObjectFit, RenderImage, div, img, point, px};

use crate::assets::{FONT_DISPLAY, FONT_MONO, FONT_SANS};
use crate::theme::{
    ACCENT_EMERALD, ACCENT_GOLD, ACCENT_SKY, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_DIM,
    TEXT_LOW, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, black_a, border_high, border_line, c,
    c_alpha, white_a,
};

/// Floating glass tooltip matching `<GameTooltip />` from `DESIGN.md`.
pub fn tooltip_card(
    title: String,
    subtitle: Option<String>,
    description: Option<String>,
    icon: Option<Arc<RenderImage>>,
) -> AnyElement {
    div()
        .max_w(px(274.0))
        .rounded(px(12.0))
        .bg(c_alpha(SURFACE_1, 0.96))
        .border_1()
        .border_color(white_a(0.15))
        .px(px(12.0))
        .py(px(10.0))
        .shadow(vec![BoxShadow {
            color: black_a(0.75),
            offset: point(px(0.0), px(14.0)),
            blur_radius: px(32.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .flex()
        .items_start()
        .gap(px(10.0))
        .when_some(icon, |el, render_img| {
            el.child(
                div()
                    .flex_shrink_0()
                    .w(px(34.0))
                    .h(px(34.0))
                    .rounded(px(8.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(border_high())
                    .child(img(render_img).size_full().object_fit(ObjectFit::Cover)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .min_w_0()
                .child(
                    div()
                        .font_family(FONT_SANS)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(12.5))
                        .text_color(c(TEXT_PRIMARY))
                        .child(title),
                )
                .when_some(subtitle, |el, sub| {
                    el.child(
                        div()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(ACCENT_GOLD))
                            .child(sub),
                    )
                })
                .when_some(description, |el, desc| {
                    el.child(
                        div()
                            .font_family(FONT_SANS)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child(desc),
                    )
                }),
        )
        .into_any_element()
}

/// Crisp, full-color game icon (champion, item, rune, spell, augment) fetched via the
/// shared LRU cache with initials fallback when loading or missing.
pub fn game_icon(
    cache: &Arc<SharedImageCache>,
    rt: &tokio::runtime::Handle,
    url: Option<&str>,
    fallback_label: &str,
    size_px: f32,
    radius_px: f32,
    border_color: Hsla,
    crop_border: bool,
    request_now: bool,
) -> AnyElement {
    let lookup = match (url, request_now) {
        (Some(u), true) if !u.is_empty() => {
            if crop_border {
                Some(cache.get_or_request(u, rt))
            } else {
                Some(cache.get_or_request_uncropped(u, rt))
            }
        }
        _ => None,
    };

    let initials: String = fallback_label.chars().take(2).collect();

    let inner: AnyElement = match lookup {
        Some(ImageLookup::Ready(render_img)) => img(render_img)
            .size_full()
            .object_fit(if crop_border {
                ObjectFit::Cover
            } else {
                ObjectFit::Contain
            })
            .into_any_element(),
        Some(ImageLookup::Failed) => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px((size_px * 0.34).clamp(9.0, 14.0)))
            .font_family(FONT_MONO)
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(c(TEXT_MUTED))
            .child(initials)
            .into_any_element(),
        _ => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px((size_px * 0.32).clamp(9.0, 13.0)))
            .font_family(FONT_MONO)
            .text_color(c(TEXT_DIM))
            .child(initials)
            .into_any_element(),
    };

    div()
        .relative()
        .flex_shrink_0()
        .w(px(size_px))
        .h(px(size_px))
        .rounded(px(radius_px))
        .overflow_hidden()
        .bg(c(SURFACE_3))
        .child(inner)
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius_px))
                .border_1()
                .border_color(border_color),
        )
        .into_any_element()
}

/// Signature Obsidian Dither 3x3 px dot-matrix divider (`.dither-rule` in `index.css`).
pub fn dither_rule(mx_px: f32) -> AnyElement {
    let dots = dither_rule_image(0xffffff, 0.17, false);
    div()
        .mx(px(mx_px))
        .h(px(3.0))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .child(img(dots).size_full().object_fit(ObjectFit::Fill))
        .into_any_element()
}

/// Accented `.dither-rule` with smooth horizontal edge fade (`.df-dock::before` in `draft.css`).
pub fn dither_rule_accent(accent_hex: u32, alpha: f32) -> AnyElement {
    let dots = dither_rule_image(accent_hex, alpha, true);
    div()
        .h(px(3.0))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .child(img(dots).size_full().object_fit(ObjectFit::Fill))
        .into_any_element()
}

/// Compact stat box used in Settings and analytics strips.
pub fn stat_box(label: impl Into<String>, value: impl Into<String>) -> AnyElement {
    div()
        .flex_1()
        .min_w(px(120.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(border_line())
        .bg(c(SURFACE_1))
        .px(px(14.0))
        .py(px(10.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .font_family(FONT_SANS)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(10.5))
                .text_color(c(TEXT_LOW))
                .child(label.into().to_uppercase()),
        )
        .child(
            div()
                .font_family(FONT_MONO)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(12.0))
                .text_color(c(TEXT_PRIMARY))
                .child(value.into()),
        )
        .into_any_element()
}

/// Obsidian Dither toggle switch visual (`ToggleSwitch.tsx`: h-5 w-9, knob h-3.5 w-3.5).
pub fn toggle_switch(checked: bool) -> gpui::Div {
    div()
        .w(px(36.0))
        .h(px(20.0))
        .rounded_full()
        .p(px(2.0))
        .flex()
        .items_center()
        .when(checked, |el| {
            el.justify_end()
                .bg(c(0xf2f2f3))
                .border_1()
                .border_color(white_a(0.8))
        })
        .when(!checked, |el| {
            el.justify_start()
                .bg(c(0x1e1e24))
                .border_1()
                .border_color(white_a(0.12))
        })
        .cursor_pointer()
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded_full()
                .bg(if checked { c(0x0e0e10) } else { c(0x8e8e98) }),
        )
}

/// LED status dot (live emerald / in-game sky / offline muted).
pub fn led_dot(state: &str, mini: bool) -> AnyElement {
    let sz = if mini { 5.0 } else { 7.0 };
    let color = match state {
        "ingame" => c(ACCENT_SKY),
        "live" | "connected" => c(ACCENT_EMERALD),
        _ => c(TEXT_MUTED),
    };
    div()
        .w(px(sz))
        .h(px(sz))
        .rounded_full()
        .flex_shrink_0()
        .bg(color)
        .into_any_element()
}

/// Shared View Masthead (`ViewMasthead.tsx` + `.ds-mast` in shell.css): 136px tall
/// Rift panorama cover-cropped from the right with a left-to-right fade, display
/// title (`clamp(26px, 3vw, 34px)`), optional `Patch <b>pill</b>` and controls slot.
pub fn view_masthead(
    title: impl Into<String>,
    patch: Option<&str>,
    rift_img: Arc<RenderImage>,
    viewport_w: f32,
    controls: Vec<AnyElement>,
) -> AnyElement {
    let img_w = viewport_w.max(720.0);
    let img_h = img_w * (144.0 / 896.0);
    let top_crop = (img_h - 136.0) / 2.0;
    let title_px = (viewport_w * 0.03).clamp(26.0, 34.0);
    let pad_px = (viewport_w * 0.02).clamp(16.0, 26.0);

    div()
        .relative()
        .h(px(136.0))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .border_b_1()
        .border_color(border_line())
        .flex()
        .items_center()
        // `.ds-mast-canvas`: full-bleed cover-cropped Rift panorama
        .child(
            div()
                .absolute()
                .top(px(-top_crop))
                .right(px(0.0))
                .w(px(img_w))
                .h(px(img_h))
                .child(img(rift_img).w_full().h_full().object_fit(ObjectFit::Fill)),
        )
        // Mask: linear-gradient(to right, transparent 4%, #000 62%)
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(gpui::linear_gradient(
                    90.0,
                    gpui::linear_color_stop(c(SURFACE_0), 0.0),
                    gpui::linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.68),
                )),
        )
        // Mask: linear-gradient(to top, transparent, #000 18%)
        .child(
            div()
                .absolute()
                .inset_0()
                .bg(gpui::linear_gradient(
                    180.0,
                    gpui::linear_color_stop(c_alpha(SURFACE_0, 0.0), 0.0),
                    gpui::linear_color_stop(c(SURFACE_0), 1.0),
                )),
        )
        // `.ds-mast::before`: 4x4 px faded dot-matrix grain on left
        .child(
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .child(
                    img(masthead_dither_grain_image())
                        .w(px(640.0))
                        .h_full()
                        .object_fit(ObjectFit::Cover),
                ),
        )
        // Content container `.ds-mast-in`
        .child(
            div()
                .relative()
                .w_full()
                .max_w(px(1220.0))
                .mx_auto()
                .px(px(pad_px))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .font_family(FONT_DISPLAY)
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_size(px(title_px))
                                .line_height(px(title_px))
                                .text_color(c(TEXT_PRIMARY))
                                .child(title.into()),
                        )
                        .when_some(patch, |el, p| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(5.0))
                                    .bg(white_a(0.04))
                                    .border_1()
                                    .border_color(border_line())
                                    .font_family(FONT_MONO)
                                    .text_size(px(11.0))
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Patch")
                                    .child(
                                        div()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(c(0xe4e4e7))
                                            .child(p.to_string()),
                                    ),
                            )
                        }),
                )
                .when(!controls.is_empty(), |el| {
                    el.child(div().flex().items_center().gap(px(8.0)).children(controls))
                }),
        )
        .into_any_element()
}
