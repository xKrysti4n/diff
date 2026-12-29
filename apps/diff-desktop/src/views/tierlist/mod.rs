mod board;
mod controls;
pub mod landscape;
mod table;

use diff_graphics::{ImageLookup, patyna_rail_dither_image, patyna_rail_dither_layout};
use diff_types::{ChampionId, GameMode, RankTier, Role, Tier};
use diff_ui::{
    FONT_DISPLAY, FONT_MONO, FONT_SANS, PATYNA_ACCENT, PATYNA_BASE, PATYNA_COAL, PATYNA_HOVER,
    PATYNA_RAISED, PATYNA_SURFACE, PATYNA_TEXT_MUTED, PATYNA_TEXT_NUM, PATYNA_TEXT_PRIMARY,
    PATYNA_TEXT_SECONDARY, black_a, c, c_alpha, game_icon, patyna_border, patyna_border_seam,
    patyna_frame, patyna_selected, patyna_tier_hex, patyna_wr_tone, rank_crest_color, tooltip_card,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, BoxShadow, Context, Focusable, MouseButton, ObjectFit, SharedString, Window,
    deferred, div, img, point, px, relative, svg, uniform_list,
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

/// Returns `(variant_id, board_opacity, table_opacity)` for each tier's Patyna Bayer rail motif.
/// Higher tiers (`S+`, `S`, `A`) receive taller, richer, more distinctive motifs.
pub(super) fn patyna_tier_rail_style(tier: Tier) -> (u8, f32, f32) {
    match tier {
        Tier::SPlus => (0, 0.78, 0.72),
        Tier::S => (1, 0.74, 0.68),
        Tier::A => (2, 0.70, 0.64),
        Tier::B => (3, 0.62, 0.56),
        Tier::C => (4, 0.56, 0.50),
        Tier::D => (5, 0.48, 0.44),
    }
}

#[derive(Debug, Clone, Copy)]
struct LayoutMetrics {
    width: f32,
    show_valleys: bool,
    center_w: f32,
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
        let geom = landscape::patyna_backdrop_geometry(width);
        // Match `patyna-live.html` (`1376 / 1600 = 0.86`, leaving exact 7% left & right margins
        // so the unified 800x382 left and right fortresses, bridges and forests frame the board).
        let center_w = if show_valleys {
            (width * 0.86).round()
        } else {
            width
        };

        let (pad, side, row_h, head_h, icon_sz, board_icon_sz, counter_sz) = if width >= 1700.0 {
            (0.0, 76.0, 62.0, 44.0, 40.0, 38.0, 26.0)
        } else if width >= 1400.0 {
            (0.0, 70.0, 58.0, 40.0, 38.0, 36.0, 26.0)
        } else if width > 1010.0 {
            (24.0, 70.0, 58.0, 40.0, 38.0, 34.0, 26.0)
        } else if width > 840.0 {
            (18.0, 58.0, 54.0, 38.0, 36.0, 32.0, 24.0)
        } else if width > 693.0 {
            (16.0, 54.0, 52.0, 36.0, 34.0, 32.0, 22.0)
        } else if width > 562.0 {
            (14.0, 48.0, 50.0, 36.0, 32.0, 32.0, 21.0)
        } else {
            (12.0, 40.0, 48.0, 34.0, 30.0, 30.0, 20.0)
        };

        let content_inner = (center_w - pad * 2.0 - side - 24.0).max(200.0);
        let free_cols = ((content_inner / 176.0).floor() as usize).clamp(2, 6);

        Self {
            width,
            show_valleys,
            center_w,
            pad,
            side,
            row_h,
            head_h,
            icon_sz,
            board_icon_sz,
            counter_sz,
            mast_h: geom.mast_h,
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
        _m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .mx(px(14.0))
            .my(px(8.0))
            .px(px(14.0))
            .py(px(9.0))
            .rounded(px(8.0))
            .bg(c_alpha(0xef4444, 0.12))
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
                    .bg(c(PATYNA_SURFACE))
                    .border_1()
                    .border_color(patyna_frame())
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(PATYNA_TEXT_PRIMARY))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.image_cache.clear_failures();
                        this.fetch_tier_list(cx);
                    }))
                    .child(
                        svg()
                            .path("diff/icon-refresh.svg")
                            .size(px(13.0))
                            .text_color(c(PATYNA_TEXT_PRIMARY)),
                    )
                    .child("Retry"),
            )
            .into_any_element()
    }

    fn tl_render_empty_or_loading(&self, _m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        if self.tl_model.loading && self.tl_model.entries.is_empty() {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(c(PATYNA_TEXT_SECONDARY))
                .child("Loading tier list…")
                .into_any_element();
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(c(PATYNA_TEXT_SECONDARY))
                    .child("No champions match these filters."),
            )
            .child(
                div()
                    .id("clear-filters-btn")
                    .h(px(30.0))
                    .px(px(13.0))
                    .rounded(px(6.0))
                    .bg(c(PATYNA_SURFACE))
                    .border_1()
                    .border_color(patyna_frame())
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(PATYNA_TEXT_PRIMARY))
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
        let has_rows = !self.tl_model.rows.is_empty();
        let error_msg = self.tl_model.error.clone();
        let count = self.tl_model.rows.len();
        let is_matrix = self.tl_model.is_matrix();

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(c(PATYNA_BASE))
            .flex()
            .justify_center()
            // Single seamless 800x382 Patyna landscape spanning the entire masthead & side margins
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(self.patyna_backdrop.clone()),
            )
            // Center Tier List column (transparent over masthead so landscape flows behind title)
            .child(
                div()
                    .relative()
                    .h_full()
                    .min_h_0()
                    .when(m.show_valleys, |el| el.w(px(m.center_w)))
                    .when(!m.show_valleys, |el| el.w(relative(1.0)))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(self.tl_render_masthead(m, cx))
                    // Framed Patyna Tier List card (filters bar + board/table)
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .mx(px(m.pad))
                            .rounded(px(8.0))
                            .bg(c(PATYNA_BASE))
                            .border_1()
                            .border_color(patyna_frame())
                            .shadow(vec![BoxShadow {
                                color: black_a(0.32),
                                offset: point(px(0.0), px(12.0)),
                                blur_radius: px(28.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                            .flex()
                            .flex_col()
                            .child(self.tl_render_toolbar(m, window, cx))
                            .when_some(error_msg, |el, err| {
                                el.child(self.tl_render_error_banner(&err, m, cx))
                            })
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .rounded_b(px(7.0))
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    .child(if !has_rows {
                                        self.tl_render_empty_or_loading(m, cx)
                                    } else if self.tl_model.is_board() {
                                        self.tl_render_board_view(m, cx)
                                    } else {
                                        self.tl_render_table_view(m, cx)
                                    }),
                            ),
                    )
                    // Compact summary footer
                    .child(
                        div()
                            .px(px(m.pad))
                            .py(px(9.0))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(11.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(c(PATYNA_TEXT_NUM))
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
                                                .text_color(c(PATYNA_TEXT_MUTED)),
                                        )
                                        .child("Click a role or tier to filter"),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}
