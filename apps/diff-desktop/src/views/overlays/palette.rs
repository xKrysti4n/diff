use diff_ui::{
    ACCENT_GOLD, FONT_MONO, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3, TEXT_DIM, TEXT_LOW,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, black_a, border_high, border_line, c, game_icon,
};
use gpui::prelude::*;
use gpui::{AnyElement, BoxShadow, Context, MouseButton, div, point, px, svg};
use gpui_component::input::Input;

use crate::models::{DraftPickerTarget, PaletteItem, PaletteMode, build_palette_items};
use crate::shell::DiffDesktopShell;

impl DiffDesktopShell {
    pub fn render_command_palette(&self, mode: PaletteMode, cx: &mut Context<Self>) -> AnyElement {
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
                                    .child("â†‘â†“ navigate Â· Enter select Â· Esc close"),
                            ),
                    ),
            )
            .into_any_element()
    }
}
