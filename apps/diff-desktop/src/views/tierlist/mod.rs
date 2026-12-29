mod board;
mod controls;
mod table;
use diff_graphics::{ImageLookup, masthead_dither_grain_image, tier_cell_dither_image};
use diff_types::{ChampionId, GameMode, RankTier, Role, Tier};
use diff_ui::{
    ACCENT_ICE, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0, SURFACE_1, SURFACE_2, SURFACE_3,
    TEXT_DIM, TEXT_LOW, TEXT_PRIMARY, TEXT_SECONDARY, TEXT_STAT, black_a, border_high, border_line,
    border_seam, c, c_alpha, dither_rule, game_icon, rank_crest_color, tier_hex, tooltip_card,
    white_a, wr_tone,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, Focusable, MouseButton, ObjectFit, SharedString, Window,
    deferred, div, img, linear_color_stop, linear_gradient, point, px, relative, svg, uniform_list,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;
use gpui_component::tooltip::Tooltip;

use crate::data::{
    MODES, OpenMenu, RANKS, ROLES_ALL, ROLES_FIVE, RankedEntry, SortDir, SortField, TierPack,
    ViewStyle, VirtualTableRow, fmt_int, fmt_pct, mode_icon_path, mode_label, rank_crest_path,
    rank_label, role_display, role_icon_path, tier_label,
};
use crate::shell::DiffDesktopShell;

const ROW_OVERSCAN: usize = 8;

#[derive(Debug, Clone, Copy)]
struct LayoutMetrics {
    width: f32,
    show_valleys: bool,
    gutter: f32,
    pad: f32,
    side: f32,
    row_h: f32,
    head_h: f32,
    icon_sz: f32,
    board_icon_sz: f32,
    counter_sz: f32,
    mast_h: f32,
    show_meter: bool,
    show_games: bool,
    show_counters: bool,
    show_pos: bool,
    compact_segments: bool,
    free_cols: usize,
}

impl LayoutMetrics {
    fn for_width(width: f32) -> Self {
        let show_valleys = width >= 1400.0;
        let center_w = if show_valleys {
            (width * 0.71).clamp(1090.0, 1260.0)
        } else {
            width
        };
        let gutter = if show_valleys {
            ((width - center_w) * 0.5).max(0.0)
        } else {
            0.0
        };

        let (pad, side, row_h, head_h, icon_sz, board_icon_sz, counter_sz, mast_h) =
            if width >= 1700.0 {
                (24.0, 76.0, 64.0, 44.0, 40.0, 46.0, 26.0, 144.0)
            } else if width >= 1400.0 {
                (24.0, 70.0, 60.0, 40.0, 40.0, 40.0, 26.0, 144.0)
            } else if width > 1010.0 {
                (24.0, 70.0, 60.0, 40.0, 40.0, 38.0, 26.0, 136.0)
            } else if width > 840.0 {
                (18.0, 58.0, 56.0, 38.0, 36.0, 33.0, 24.0, 136.0)
            } else if width > 693.0 {
                (16.0, 54.0, 54.0, 36.0, 35.0, 33.0, 22.0, 124.0)
            } else if width > 562.0 {
                (14.0, 48.0, 51.0, 36.0, 32.0, 36.0, 21.0, 124.0)
            } else {
                (12.0, 40.0, 49.0, 34.0, 30.0, 32.0, 20.0, 110.0)
            };

        let content_inner = (center_w - pad * 2.0 - side - 24.0).max(200.0);
        let free_cols = ((content_inner / 166.0).floor() as usize).clamp(2, 6);

        Self {
            width,
            show_valleys,
            gutter,
            pad,
            side,
            row_h,
            head_h,
            icon_sz,
            board_icon_sz,
            counter_sz,
            mast_h,
            show_meter: width > 840.0,
            show_games: width > 693.0,
            show_counters: width > 562.0,
            show_pos: width > 562.0,
            compact_segments: width <= 693.0,
            free_cols,
        }
    }
}

impl DiffDesktopShell {
    fn tl_handle_mode_select(
        &mut self,
        mode: GameMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mode = mode;
        if self.tl_model.select_mode(mode, &self.catalog) {
            self.tl_search_input
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.fetch_tier_list(cx);
        } else {
            cx.notify();
        }
    }

    fn tl_handle_rank_select(&mut self, rank: RankTier, cx: &mut Context<Self>) {
        if self.tl_model.select_rank(rank) {
            self.fetch_tier_list(cx);
        } else {
            cx.notify();
        }
    }

    fn tl_clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tl_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.tl_model.set_search(String::new(), &self.catalog);
        self.reset_tl_scroll();
        cx.notify();
    }

    fn tl_reset_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tl_search_input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.tl_model.reset_filters(&self.catalog);
        self.reset_tl_scroll();
        cx.notify();
    }

    fn tl_champion_icon(
        &self,
        champion_id: ChampionId,
        size_px: f32,
        radius_px: f32,
        border_color: gpui::Hsla,
        request_now: bool,
    ) -> AnyElement {
        let name = self.catalog.champion_name(champion_id);
        let url = self.catalog.champion_icon(champion_id);
        game_icon(
            &self.image_cache,
            &self.rt,
            url,
            &name,
            size_px,
            radius_px,
            border_color,
            true,
            request_now,
        )
    }

    fn tl_render_error_banner(
        &self,
        err: &str,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .mx(px(m.pad))
            .mb(px(10.0))
            .px(px(14.0))
            .py(px(10.0))
            .rounded(px(10.0))
            .bg(c_alpha(0xef4444, 0.10))
            .border_1()
            .border_color(c_alpha(0xef4444, 0.32))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(c(0xfca5a5))
                    .child(format!("Failed to load tier list: {err}")),
            )
            .child(
                div()
                    .id("retry-tierlist-btn")
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(white_a(0.08))
                    .border_1()
                    .border_color(white_a(0.16))
                    .hover(|s| s.bg(white_a(0.14)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(TEXT_PRIMARY))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.image_cache.clear_failures();
                        this.fetch_tier_list(cx);
                    }))
                    .child(
                        svg()
                            .path("diff/icon-refresh.svg")
                            .size(px(13.0))
                            .text_color(c(TEXT_PRIMARY)),
                    )
                    .child("Retry"),
            )
            .into_any_element()
    }

    fn tl_render_empty_or_loading(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        if self.tl_model.loading && self.tl_model.entries.is_empty() {
            return div()
                .flex_1()
                .mx(px(m.pad))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(c(TEXT_SECONDARY))
                .child("Loading tier listâ€¦")
                .into_any_element();
        }
        div()
            .flex_1()
            .mx(px(m.pad))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(c(TEXT_SECONDARY))
                    .child("No champions match these filters."),
            )
            .child(
                div()
                    .id("clear-filters-btn")
                    .h(px(30.0))
                    .px(px(13.0))
                    .rounded(px(7.0))
                    .border_1()
                    .border_color(border_high())
                    .hover(|s| s.bg(white_a(0.075)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(TEXT_PRIMARY))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.tl_reset_filters(window, cx);
                    }))
                    .child("Clear filters"),
            )
            .into_any_element()
    }

    pub fn render_tierlist_screen(
        &self,
        vp_w: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let m = LayoutMetrics::for_width(vp_w);
        let west_valley = self.scene.west.clone();
        let east_valley = self.scene.east.clone();
        let has_rows = !self.tl_model.rows.is_empty();
        let error_msg = self.tl_model.error.clone();
        let count = self.tl_model.rows.len();
        let is_matrix = self.tl_model.is_matrix();

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(SURFACE_0))
            .flex()
            .justify_center()
            .when(m.show_valleys && m.gutter > 16.0, |el| {
                el.when_some(west_valley, |el2, img_west| {
                    el2.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(m.gutter))
                            .overflow_hidden()
                            .child(img(img_west).size_full().object_fit(ObjectFit::Cover)),
                    )
                })
            })
            .when(m.show_valleys && m.gutter > 16.0, |el| {
                el.when_some(east_valley, |el2, img_east| {
                    el2.child(
                        div()
                            .absolute()
                            .right_0()
                            .top_0()
                            .bottom_0()
                            .w(px(m.gutter))
                            .overflow_hidden()
                            .child(img(img_east).size_full().object_fit(ObjectFit::Cover)),
                    )
                })
            })
            .child(
                div()
                    .relative()
                    .h_full()
                    .min_h_0()
                    .when(m.show_valleys, |el| {
                        el.w(px((m.width * 0.71).clamp(1090.0, 1260.0)))
                    })
                    .when(!m.show_valleys, |el| el.w(relative(1.0)))
                    .bg(c(SURFACE_0))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.tl_render_masthead(m, cx))
                    .child(dither_rule(m.pad))
                    .child(self.tl_render_toolbar(m, window, cx))
                    .when_some(error_msg, |el, err| {
                        el.child(self.tl_render_error_banner(&err, m, cx))
                    })
                    .child(if !has_rows {
                        self.tl_render_empty_or_loading(m, cx)
                    } else if self.tl_model.is_board() {
                        self.tl_render_board_view(m, cx)
                    } else {
                        self.tl_render_table_view(m, cx)
                    })
                    .child(
                        div()
                            .px(px(m.pad))
                            .py(px(10.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.0))
                            .text_color(c(TEXT_LOW))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(TEXT_SECONDARY))
                                            .child(count.to_string()),
                                    )
                                    .child(if count == 1 { "champion" } else { "champions" }),
                            )
                            .when(is_matrix && m.width > 562.0, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            svg()
                                                .path("diff/icon-click.svg")
                                                .size(px(13.0))
                                                .text_color(c(TEXT_LOW)),
                                        )
                                        .child("Select a role for detailed stats"),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
