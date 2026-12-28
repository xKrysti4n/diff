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
    fn tl_handle_mode_select(&mut self, mode: GameMode, window: &mut Window, cx: &mut Context<Self>) {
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

    fn tl_render_masthead(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let is_ranked = self.tl_model.is_ranked();
        let active_mode = self.tl_model.mode;
        let active_rank = self.tl_model.rank;
        let open_menu = self.tl_model.open_menu;
        let rift_img = self.scene.rift.clone();

        div()
            .relative()
            .h(px(m.mast_h))
            .w_full()
            .flex_shrink_0()
            .px(px(m.pad))
            .flex()
            .items_center()
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .flex()
                    .justify_end()
                    .items_center()
                    .child(
                        img(rift_img)
                            .w(px(896.0))
                            .h(px(144.0))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            // `.tl-mast::before`: 4x4 px faded dot-matrix grain on left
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
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(15.0))
                            .child(
                                div()
                                    .font_family(FONT_DISPLAY)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(34.0))
                                    .line_height(px(34.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child("Tier List"),
                            )
                            .child(div().h(px(14.0)).w(px(1.0)).bg(border_high()).mt(px(4.0)))
                            .child(
                                div()
                                    .pt(px(4.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c(TEXT_SECONDARY))
                                    .child("Patch")
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .text_color(c(TEXT_PRIMARY))
                                            .child(self.catalog.patch.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.tl_render_mode_selector(active_mode, open_menu, cx))
                            .when(is_ranked, |el| {
                                el.child(self.tl_render_rank_selector(active_rank, open_menu, cx))
                            }),
                    ),
            )
            .into_any_element()
    }

    fn tl_render_mode_selector(
        &self,
        active_mode: GameMode,
        open_menu: Option<OpenMenu>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = open_menu == Some(OpenMenu::Mode);
        div()
            .relative()
            .child(
                div()
                    .id("mode-trigger")
                    .h(px(34.0))
                    .pl(px(11.0))
                    .pr(px(10.0))
                    .rounded(px(8.0))
                    .bg(if is_open {
                        c(SURFACE_3)
                    } else {
                        c_alpha(SURFACE_2, 0.90)
                    })
                    .border_1()
                    .border_color(if is_open { white_a(0.19) } else { white_a(0.11) })
                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.19)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(TEXT_PRIMARY))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tl_model.open_menu = if this.tl_model.open_menu == Some(OpenMenu::Mode) {
                            None
                        } else {
                            Some(OpenMenu::Mode)
                        };
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(mode_icon_path(active_mode))
                            .size(px(15.0))
                            .text_color(c(TEXT_STAT)),
                    )
                    .child(mode_label(active_mode))
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(14.0))
                            .ml(px(4.0))
                            .text_color(c(TEXT_SECONDARY)),
                    ),
            )
            .when(is_open, |el| {
                el.child(
                    deferred(
                        div()
                            .id("mode-popover")
                            .absolute()
                            .top(px(40.0))
                            .left_0()
                            .min_w(px(184.0))
                            .p(px(5.0))
                            .rounded(px(12.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_high())
                            .shadow(vec![BoxShadow {
                                color: black_a(0.65),
                                offset: point(px(0.0), px(12.0)),
                                blur_radius: px(28.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(MODES.into_iter().map(|mode| {
                                let selected = mode == active_mode;
                                div()
                                    .id(SharedString::from(format!("mode-opt-{mode:?}")))
                                    .h(px(34.0))
                                    .px(px(9.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(selected, |r| r.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    .when(!selected, |r| {
                                        r.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.tl_handle_mode_select(mode, window, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path(mode_icon_path(mode))
                                            .size(px(15.0))
                                            .text_color(c(TEXT_STAT)),
                                    )
                                    .child(div().flex_1().child(mode_label(mode)))
                                    .when(selected, |r| {
                                        r.child(
                                            svg()
                                                .path("diff/icon-check.svg")
                                                .size(px(14.0))
                                                .text_color(c(TEXT_PRIMARY)),
                                        )
                                    })
                            })),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }

    fn tl_render_rank_selector(
        &self,
        active_rank: RankTier,
        open_menu: Option<OpenMenu>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_open = open_menu == Some(OpenMenu::Rank);
        div()
            .relative()
            .child(
                div()
                    .id("rank-trigger")
                    .h(px(34.0))
                    .pl(px(10.0))
                    .pr(px(10.0))
                    .rounded(px(8.0))
                    .bg(if is_open {
                        c(SURFACE_3)
                    } else {
                        c_alpha(SURFACE_2, 0.90)
                    })
                    .border_1()
                    .border_color(if is_open { white_a(0.19) } else { white_a(0.11) })
                    .hover(|s| s.bg(c(SURFACE_3)).border_color(white_a(0.19)))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(TEXT_PRIMARY))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tl_model.open_menu = if this.tl_model.open_menu == Some(OpenMenu::Rank) {
                            None
                        } else {
                            Some(OpenMenu::Rank)
                        };
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(rank_crest_path(active_rank))
                            .size(px(18.0))
                            .text_color(rank_crest_color(active_rank)),
                    )
                    .child(rank_label(active_rank))
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(14.0))
                            .ml(px(4.0))
                            .text_color(c(TEXT_SECONDARY)),
                    ),
            )
            .when(is_open, |el| {
                el.child(
                    deferred(
                        div()
                            .id("rank-popover")
                            .absolute()
                            .top(px(40.0))
                            .left_0()
                            .min_w(px(176.0))
                            .p(px(5.0))
                            .rounded(px(12.0))
                            .bg(c(SURFACE_1))
                            .border_1()
                            .border_color(border_high())
                            .shadow(vec![BoxShadow {
                                color: black_a(0.65),
                                offset: point(px(0.0), px(12.0)),
                                blur_radius: px(28.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .children(RANKS.into_iter().map(|(rank, label)| {
                                let selected = rank == active_rank;
                                div()
                                    .id(SharedString::from(format!("rank-opt-{rank:?}")))
                                    .h(px(34.0))
                                    .px(px(9.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(selected, |r| r.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    .when(!selected, |r| {
                                        r.text_color(c(TEXT_SECONDARY))
                                            .hover(|s| s.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.tl_handle_rank_select(rank, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path(rank_crest_path(rank))
                                            .size(px(18.0))
                                            .text_color(rank_crest_color(rank)),
                                    )
                                    .child(div().flex_1().child(label))
                                    .when(selected, |r| {
                                        r.child(
                                            svg()
                                                .path("diff/icon-check.svg")
                                                .size(px(14.0))
                                                .text_color(c(TEXT_PRIMARY)),
                                        )
                                    })
                            })),
                    )
                    .with_priority(2),
                )
            })
            .into_any_element()
    }

    fn tl_render_toolbar(
        &self,
        m: LayoutMetrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view_style = self.tl_model.view_style;
        let is_ranked = self.tl_model.is_ranked();
        let is_matrix = self.tl_model.is_matrix();
        let active_role = self.tl_model.role;
        let has_search = !self.tl_model.search.is_empty();
        let search_focused = self.tl_search_input.read(cx).focus_handle(cx).is_focused(window);
        let search_w = if m.width <= 693.0 {
            152.0
        } else if m.width <= 1010.0 {
            190.0
        } else {
            232.0
        };

        div()
            .mx(px(m.pad))
            .py(px(12.0))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(
                div()
                    .p(px(3.0))
                    .rounded(px(9.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(border_line())
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id("view-board-btn")
                            .h(px(28.0))
                            .px(if m.compact_segments { px(8.0) } else { px(12.0) })
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .when(view_style == ViewStyle::Board, |b| {
                                b.bg(c(TEXT_PRIMARY))
                                    .text_color(c(SURFACE_0))
                                    .font_weight(gpui::FontWeight::BOLD)
                            })
                            .when(view_style != ViewStyle::Board, |b| {
                                b.text_color(c(0x9798a4))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .hover(|s| s.bg(white_a(0.075)).text_color(c(0xffffff)))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tl_model.set_view_style(ViewStyle::Board, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-board.svg")
                                    .size(px(14.0))
                                    .text_color(if view_style == ViewStyle::Board {
                                        c(SURFACE_0)
                                    } else {
                                        c(0x9798a4)
                                    }),
                            )
                            .when(!m.compact_segments, |b| b.child("Board")),
                    )
                    .child(
                        div()
                            .id("view-table-btn")
                            .h(px(28.0))
                            .px(if m.compact_segments { px(8.0) } else { px(12.0) })
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .when(view_style == ViewStyle::Table, |b| {
                                b.bg(c(TEXT_PRIMARY))
                                    .text_color(c(SURFACE_0))
                                    .font_weight(gpui::FontWeight::BOLD)
                            })
                            .when(view_style != ViewStyle::Table, |b| {
                                b.text_color(c(0x9798a4))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .hover(|s| s.bg(white_a(0.075)).text_color(c(0xffffff)))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tl_model.set_view_style(ViewStyle::Table, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-table.svg")
                                    .size(px(14.0))
                                    .text_color(if view_style == ViewStyle::Table {
                                        c(SURFACE_0)
                                    } else {
                                        c(0x9798a4)
                                    }),
                            )
                            .when(!m.compact_segments, |b| b.child("Table")),
                    ),
            )
            .when(is_ranked && !is_matrix, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children(ROLES_ALL.into_iter().map(|role_opt| {
                            let active = active_role == role_opt;
                            let id = match role_opt {
                                None => "role-all",
                                Some(Role::Top) => "role-top",
                                Some(Role::Jungle) => "role-jungle",
                                Some(Role::Mid) => "role-mid",
                                Some(Role::Adc) => "role-adc",
                                Some(Role::Support) => "role-support",
                            };
                            let tip = role_opt.map(role_display).unwrap_or("All roles");

                            div()
                                .id(id)
                                .h(px(34.0))
                                .when(role_opt.is_none(), |b| b.px(px(13.0)).mr(px(3.0)))
                                .when(role_opt.is_some(), |b| b.w(px(40.0)))
                                .rounded(px(7.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(7.0))
                                .cursor_pointer()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::BOLD)
                                .when(active, |b| b.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY)))
                                .when(!active, |b| {
                                    b.text_color(c(0x9798a4))
                                        .hover(|s| s.bg(white_a(0.075)).text_color(c(0xffffff)))
                                })
                                .tooltip(move |window, cx| {
                                    Tooltip::element(move |_, _| {
                                        tooltip_card(tip.to_string(), None, None, None)
                                    })
                                    .build(window, cx)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.tl_model.select_role(role_opt, &this.catalog);
                                    this.reset_tl_scroll();
                                    cx.notify();
                                }))
                                .child(match role_opt {
                                    None => div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .child(
                                            svg()
                                                .path("diff/icon-layers.svg")
                                                .size(px(15.0))
                                                .text_color(if active {
                                                    c(TEXT_PRIMARY)
                                                } else {
                                                    c(0x9798a4)
                                                }),
                                        )
                                        .child("All roles")
                                        .into_any_element(),
                                    Some(r) => svg()
                                        .path(role_icon_path(r))
                                        .size(px(19.0))
                                        .text_color(if active {
                                            c(TEXT_PRIMARY)
                                        } else {
                                            c(0x9798a4)
                                        })
                                        .into_any_element(),
                                })
                        })),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .w(px(search_w))
                    .h(px(36.0))
                    .pl(px(11.0))
                    .pr(px(8.0))
                    .rounded(px(9.0))
                    .bg(c(SURFACE_1))
                    .border_1()
                    .border_color(if search_focused {
                        c(ACCENT_ICE)
                    } else {
                        border_line()
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        svg()
                            .path("diff/icon-search.svg")
                            .size(px(15.0))
                            .flex_shrink_0()
                            .text_color(c(TEXT_LOW)),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.tl_search_input)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .h(px(30.0)),
                        ),
                    )
                    .child(if has_search {
                        div()
                            .id("search-clear-btn")
                            .p(px(3.0))
                            .rounded(px(4.0))
                            .hover(|s| s.bg(white_a(0.08)))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.tl_clear_search(window, cx);
                                this.tl_search_input
                                    .update(cx, |state, cx| state.focus(window, cx));
                            }))
                            .child(
                                svg()
                                    .path("diff/icon-x.svg")
                                    .size(px(13.0))
                                    .text_color(c(TEXT_SECONDARY)),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .w(px(18.0))
                            .h(px(19.0))
                            .rounded(px(4.0))
                            .bg(c(SURFACE_2))
                            .border_1()
                            .border_color(border_line())
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(TEXT_SECONDARY))
                            .child("/")
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }

    fn tl_render_error_banner(&self, err: &str, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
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

    fn tl_render_table_header(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let is_ranked = self.tl_model.is_ranked();
        let sort_field = self.tl_model.sort_field;
        let sort_dir = self.tl_model.sort_dir;

        let sort_btn =
            |field: SortField, label: &'static str, align_end: bool, cx: &mut Context<Self>| {
                let active = sort_field == Some(field);
                let arrow_path = if sort_dir == SortDir::Asc {
                    "diff/icon-arrow-up.svg"
                } else {
                    "diff/icon-arrow-down.svg"
                };
                div()
                    .id(SharedString::from(format!("sort-{field:?}")))
                    .h_full()
                    .w_full()
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .when(align_end, |el| el.justify_end().pr(px(4.0)))
                    .when(!align_end, |el| el.justify_center())
                    .gap(px(4.0))
                    .cursor_pointer()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if active { c(TEXT_PRIMARY) } else { c(TEXT_SECONDARY) })
                    .hover(|s| s.bg(white_a(0.045)).text_color(c(0xffffff)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tl_model.toggle_sort(field, &this.catalog);
                        this.reset_tl_scroll();
                        cx.notify();
                    }))
                    .child(label.to_uppercase())
                    .when(active, |el| {
                        el.child(
                            svg()
                                .path(arrow_path)
                                .size(px(12.0))
                                .text_color(c(TEXT_PRIMARY)),
                        )
                    })
            };

        div()
            .h(px(m.head_h))
            .w_full()
            .flex_shrink_0()
            .rounded_t(px(9.0))
            .bg(c(SURFACE_2))
            .border_b_1()
            .border_color(border_line())
            .flex()
            .items_center()
            .text_size(px(10.5))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(c(TEXT_SECONDARY))
            .child(div().w(px(m.side)).flex_shrink_0().flex().justify_center().child("TIER"))
            .when(m.show_pos, |el| {
                el.child(div().w(px(44.0)).flex_shrink_0().flex().justify_center().child("#"))
            })
            .child(
                div()
                    .flex_1()
                    .min_w(px(150.0))
                    .pl(if m.show_pos { px(2.0) } else { px(8.0) })
                    .child("CHAMPION"),
            )
            .when(is_ranked, |el| {
                el.child(div().w(px(64.0)).flex_shrink_0().flex().justify_center().child("ROLE"))
            })
            .child(
                div()
                    .w(if m.show_meter { px(164.0) } else { px(88.0) })
                    .h_full()
                    .flex_shrink_0()
                    .child(sort_btn(SortField::WinRate, "Win rate", false, cx)),
            )
            .child(
                div()
                    .w(px(88.0))
                    .h_full()
                    .flex_shrink_0()
                    .child(sort_btn(SortField::PickRate, "Pick", false, cx)),
            )
            .when(is_ranked, |el| {
                el.child(
                    div()
                        .w(px(84.0))
                        .h_full()
                        .flex_shrink_0()
                        .child(sort_btn(SortField::BanRate, "Ban", false, cx)),
                )
                .when(m.show_counters, |el2| {
                    el2.child(
                        div()
                            .w(px(118.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .child("COUNTERS"),
                    )
                })
            })
            .when(m.show_games, |el| {
                el.child(
                    div()
                        .w(px(94.0))
                        .h_full()
                        .flex_shrink_0()
                        .child(sort_btn(SortField::Matches, "Games", true, cx)),
                )
            })
            .child(div().w(px(38.0)).flex_shrink_0())
            .into_any_element()
    }

    fn tl_render_virtual_row(
        &self,
        ix: usize,
        row: &VirtualTableRow,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entry = &row.item.entry;
        let is_ranked = self.tl_model.is_ranked();
        let tone_hex = tier_hex(row.tier);
        let tone = c(tone_hex);
        let name = self.catalog.champion_name(entry.champion_id);
        let wr = entry.win_rate;
        let wr_color = wr_tone(wr);
        let diff = wr - 50.0;
        let fill_frac = ((wr - 45.0) / 10.0).clamp(0.0, 1.0);
        let cid = entry.champion_id;
        let role = entry.role;

        let tier_badge: AnyElement = if row.is_first_in_tier {
            if row.tier == Tier::SPlus {
                div()
                    .flex()
                    .items_start()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(26.0))
                    .line_height(px(26.0))
                    .text_color(tone)
                    .child("S")
                    .child(
                        div()
                            .text_size(px(18.0))
                            .line_height(px(18.0))
                            .ml(px(1.0))
                            .child("+"),
                    )
                    .into_any_element()
            } else {
                div()
                    .font_family(FONT_DISPLAY)
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_size(px(26.0))
                    .line_height(px(26.0))
                    .text_color(tone)
                    .child(tier_label(row.tier))
                    .into_any_element()
            }
        } else {
            div().into_any_element()
        };

        div()
            .id(SharedString::from(format!("tl-row-{ix}-{}-{:?}", cid.0, role)))
            .h(px(m.row_h))
            .w_full()
            .flex()
            .items_center()
            .bg(white_a(0.015))
            .when(row.is_last_in_tier, |el| el.border_b_1().border_color(border_line()))
            .child(
                div()
                    .relative()
                    .w(px(m.side))
                    .h_full()
                    .flex_shrink_0()
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(c_alpha(tone_hex, 0.09), 0.0),
                        linear_color_stop(c_alpha(tone_hex, 0.02), 1.0),
                    ))
                    .border_r_1()
                    .border_color(border_seam())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.0))
                            .bg(c_alpha(tone_hex, 0.70)),
                    )
                    .child(tier_badge),
            )
            .child(
                div()
                    .id(SharedString::from(format!("tl-row-body-{ix}")))
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .when(!row.is_first_in_tier, |el| el.border_t_1().border_color(border_seam()))
                    .hover(|s| s.bg(c(SURFACE_2)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let evt = this.tl_model.select_champion(cid, role);
                        this.open_champion_from_tierlist(evt, cx);
                    }))
                    .when(m.show_pos, |el| {
                        el.child(
                            div()
                                .w(px(44.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .font_family(FONT_MONO)
                                .text_size(px(12.0))
                                .text_color(c(TEXT_LOW))
                                .child(row.item.pos.to_string()),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(150.0))
                            .pl(if m.show_pos { px(0.0) } else { px(8.0) })
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .overflow_hidden()
                            .child(self.tl_champion_icon(
                                cid,
                                m.icon_sz,
                                8.0,
                                c_alpha(tone_hex, 0.50),
                                true,
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(FONT_SANS)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(14.0))
                                    .text_color(c(TEXT_PRIMARY))
                                    .child(name.clone()),
                            ),
                    )
                    .when(is_ranked, |el| {
                        el.child(
                            div()
                                .w(px(64.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .when_some(role, |r_el, r| {
                                    r_el.child(
                                        svg()
                                            .path(role_icon_path(r))
                                            .size(px(19.0))
                                            .text_color(c(0xb4b4bf)),
                                    )
                                }),
                        )
                    })
                    .child(
                        div()
                            .w(if m.show_meter { px(164.0) } else { px(88.0) })
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_size(px(13.0))
                                    .text_color(wr_color)
                                    .child(fmt_pct(wr)),
                            )
                            .when(m.show_meter, |el| {
                                let delta_title = format!(
                                    "{}{:.1} pp vs 50%",
                                    if diff >= 0.0 { "+" } else { "" },
                                    diff
                                );
                                let sub = format!("{name} win rate");
                                let active_segs = (fill_frac * 13.0).round() as usize;
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("wr-meter-{ix}")))
                                        .relative()
                                        .w(px(52.0))
                                        .h(px(12.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(2.0))
                                        .tooltip(move |window, cx| {
                                            let t = delta_title.clone();
                                            let s = sub.clone();
                                            Tooltip::element(move |_, _| {
                                                tooltip_card(t.clone(), Some(s.clone()), None, None)
                                            })
                                            .build(window, cx)
                                        })
                                        .children((0..13).map(|seg_ix| {
                                            div()
                                                .w(px(2.0))
                                                .h(px(10.0))
                                                .bg(if seg_ix < active_segs {
                                                    wr_color
                                                } else {
                                                    white_a(0.13)
                                                })
                                        }))
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(25.0))
                                                .top(px(-1.0))
                                                .bottom(px(-1.0))
                                                .w(px(1.0))
                                                .bg(white_a(0.60)),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w(px(88.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(13.0))
                            .text_color(c(TEXT_STAT))
                            .child(fmt_pct(entry.pick_rate)),
                    )
                    .when(is_ranked, |el| {
                        el.child(
                            div()
                                .w(px(84.0))
                                .flex_shrink_0()
                                .flex()
                                .justify_center()
                                .font_family(FONT_MONO)
                                .text_size(px(13.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child(fmt_pct(entry.ban_rate)),
                        )
                        .when(m.show_counters, |el2| {
                            el2.child(
                                div()
                                    .w(px(118.0))
                                    .flex_shrink_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .children(if entry.counters.is_empty() {
                                        vec![
                                            div()
                                                .text_color(c(TEXT_LOW))
                                                .opacity(0.55)
                                                .child("—")
                                                .into_any_element(),
                                        ]
                                    } else {
                                        entry
                                            .counters
                                            .iter()
                                            .take(3)
                                            .enumerate()
                                            .map(|(c_ix, &counter_id)| {
                                                let counter_name =
                                                    self.catalog.champion_name(counter_id);
                                                let parent_name = name.clone();
                                                let tip_icon = self
                                                    .catalog
                                                    .champion_icon(counter_id)
                                                    .and_then(|u| match self
                                                        .image_cache
                                                        .get_or_request(u, &self.rt)
                                                    {
                                                        ImageLookup::Ready(im) => Some(im),
                                                        _ => None,
                                                    });
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "ctr-{ix}-{c_ix}-{}",
                                                        counter_id.0
                                                    )))
                                                    .cursor_pointer()
                                                    .tooltip(move |window, cx| {
                                                        let cn = counter_name.clone();
                                                        let pn = parent_name.clone();
                                                        let ic = tip_icon.clone();
                                                        Tooltip::element(move |_, _| {
                                                            tooltip_card(
                                                                format!("{cn} counters {pn}"),
                                                                Some("Hard Counter".into()),
                                                                Some(
                                                                    "Click to open build & matchups"
                                                                        .into(),
                                                                ),
                                                                ic.clone(),
                                                            )
                                                        })
                                                        .build(window, cx)
                                                    })
                                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                        cx.stop_propagation();
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let evt = this
                                                            .tl_model
                                                            .select_champion(counter_id, role);
                                                        this.open_champion_from_tierlist(evt, cx);
                                                    }))
                                                    .child(self.tl_champion_icon(
                                                        counter_id,
                                                        m.counter_sz,
                                                        6.0,
                                                        border_high(),
                                                        true,
                                                    ))
                                                    .into_any_element()
                                            })
                                            .collect()
                                    }),
                            )
                        })
                    })
                    .when(m.show_games, |el| {
                        el.child(
                            div()
                                .w(px(94.0))
                                .flex_shrink_0()
                                .pr(px(4.0))
                                .flex()
                                .justify_end()
                                .font_family(FONT_MONO)
                                .text_size(px(12.0))
                                .text_color(c(TEXT_SECONDARY))
                                .child(fmt_int(entry.matches)),
                        )
                    })
                    .child(
                        div()
                            .w(px(38.0))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .child(
                                svg()
                                    .path("diff/icon-chevron-right.svg")
                                    .size(px(15.0))
                                    .text_color(c(TEXT_DIM)),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn tl_render_table_view(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let row_count = self.tl_model.table_rows.len();
        let entity = cx.entity().clone();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(m.pad))
            .flex()
            .flex_col()
            .when(self.tl_model.loading && !self.tl_model.entries.is_empty(), |el| {
                el.opacity(0.65)
            })
            .child(self.tl_render_table_header(m, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        uniform_list(
                            "tierlist-virtual-table",
                            row_count,
                            move |range, _window, cx| {
                                let view = entity.read(cx);
                                let prefetch_start = range.start.saturating_sub(ROW_OVERSCAN);
                                let prefetch_end =
                                    (range.end + ROW_OVERSCAN).min(view.tl_model.table_rows.len());
                                for idx in prefetch_start..prefetch_end {
                                    if let Some(tr) = view.tl_model.table_rows.get(idx) {
                                        if let Some(url) =
                                            view.catalog.champion_icon(tr.item.entry.champion_id)
                                        {
                                            let _ = view.image_cache.get_or_request(url, &view.rt);
                                        }
                                        for &ctr in tr.item.entry.counters.iter().take(3) {
                                            if let Some(url) = view.catalog.champion_icon(ctr) {
                                                let _ =
                                                    view.image_cache.get_or_request(url, &view.rt);
                                            }
                                        }
                                    }
                                }
                                entity.update(cx, |this, cx| {
                                    range
                                        .filter_map(|ix| {
                                            this.tl_model.table_rows.get(ix).cloned().map(|tr| {
                                                this.tl_render_virtual_row(ix, &tr, m, cx)
                                            })
                                        })
                                        .collect::<Vec<_>>()
                                })
                            },
                        )
                        .size_full()
                        .track_scroll(&self.tl_table_scroll),
                    )
                    .child(Scrollbar::vertical(&self.tl_table_scroll)),
            )
            .into_any_element()
    }

    fn tl_render_board_tile(
        &self,
        entry: &RankedEntry,
        tier: Tier,
        m: LayoutMetrics,
        lane_col: Option<usize>,
        request_icon: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let e = &entry.entry;
        let cid = e.champion_id;
        let role = e.role;
        let name = self.catalog.champion_name(cid);
        let tone_hex = tier_hex(tier);
        let wr = e.win_rate;
        let wr_color = wr_tone(wr);
        let tip_sub = format!("{} Tier · {} WR", tier_label(tier), fmt_pct(wr));
        let tip_desc = format!("{} games · Click for build & matchups", fmt_int(e.matches));
        let tip_name = name.clone();
        let tip_icon = if request_icon {
            self.catalog.champion_icon(cid).and_then(|u| {
                match self.image_cache.get_or_request(u, &self.rt) {
                    ImageLookup::Ready(im) => Some(im),
                    _ => None,
                }
            })
        } else {
            None
        };

        let icon_sz = if self.tl_model.is_matrix() {
            m.board_icon_sz
        } else {
            38.0
        };

        div()
            .id(SharedString::from(format!("board-tile-{}-{:?}", cid.0, role)))
            .w_full()
            .min_w_0()
            .px(if self.tl_model.is_matrix() { px(8.0) } else { px(6.0) })
            .py(px(5.0))
            .rounded(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .hover(|s| s.bg(c(SURFACE_3)))
            .when_some(lane_col, |el, col_ix| {
                el.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    let next = if *hovered {
                        Some(col_ix)
                    } else if this.tl_hovered_role_col == Some(col_ix) {
                        None
                    } else {
                        this.tl_hovered_role_col
                    };
                    if this.tl_hovered_role_col != next {
                        this.tl_hovered_role_col = next;
                        cx.notify();
                    }
                }))
            })
            .tooltip(move |window, cx| {
                let n = tip_name.clone();
                let s = tip_sub.clone();
                let d = tip_desc.clone();
                let ic = tip_icon.clone();
                Tooltip::element(move |_, _| {
                    tooltip_card(n.clone(), Some(s.clone()), Some(d.clone()), ic.clone())
                })
                .build(window, cx)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                let evt = this.tl_model.select_champion(cid, role);
                this.open_champion_from_tierlist(evt, cx);
            }))
            .child(self.tl_champion_icon(cid, icon_sz, 8.0, c_alpha(tone_hex, 0.50), request_icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(FONT_SANS)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(if m.width <= 1010.0 && self.tl_model.is_matrix() {
                                px(12.5)
                            } else {
                                px(14.0)
                            })
                            .text_color(c(TEXT_PRIMARY))
                            .child(name),
                    )
                    .child(
                        div()
                            .font_family(FONT_MONO)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(11.5))
                            .text_color(wr_color)
                            .child(fmt_pct(wr)),
                    ),
            )
            .into_any_element()
    }

    fn tl_render_board_matrix_header(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let hovered_col = self.tl_hovered_role_col;
        div()
            .h(px(m.head_h))
            .w_full()
            .flex_shrink_0()
            .rounded_t(px(9.0))
            .bg(c(SURFACE_2))
            .border_b_1()
            .border_color(border_line())
            .flex()
            .items_center()
            .child(
                div()
                    .w(px(m.side))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(c(TEXT_SECONDARY))
                    .child("TIER"),
            )
            .children(ROLES_FIVE.into_iter().enumerate().map(|(col_ix, r)| {
                let col_hovered = hovered_col == Some(col_ix);
                let label = role_display(r);
                div()
                    .id(SharedString::from(format!("matrix-head-{r:?}")))
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .rounded(px(6.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .text_size(px(10.5))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if col_hovered { c(ACCENT_ICE) } else { c(0xb9bac3) })
                    .when(col_hovered, |el| el.bg(c_alpha(ACCENT_ICE, 0.055)))
                    .hover(|s| s.bg(c_alpha(ACCENT_ICE, 0.055)).text_color(c(ACCENT_ICE)))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        let next = if *hovered {
                            Some(col_ix)
                        } else if this.tl_hovered_role_col == Some(col_ix) {
                            None
                        } else {
                            this.tl_hovered_role_col
                        };
                        if this.tl_hovered_role_col != next {
                            this.tl_hovered_role_col = next;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tl_model.drill_into_role(r, &this.catalog);
                        this.tl_hovered_role_col = None;
                        this.reset_tl_scroll();
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(role_icon_path(r))
                            .size(px(17.0))
                            .text_color(if col_hovered { c(ACCENT_ICE) } else { c(0xb9bac3) }),
                    )
                    .when(!m.compact_segments, |el| el.child(label.to_uppercase()))
            }))
            .into_any_element()
    }

    fn tl_render_board_view(&self, m: LayoutMetrics, cx: &mut Context<Self>) -> AnyElement {
        let is_matrix = self.tl_model.is_matrix();
        let hovered_col = self.tl_hovered_role_col;
        let packs: Vec<TierPack> = self.tl_model.packs.clone();

        let scroll_y = (-f32::from(self.tl_board_scroll.offset().y)).max(0.0);
        let view_h = f32::from(self.tl_board_scroll.bounds().size.height).max(800.0);
        let vis_top = (scroll_y - 320.0).max(0.0);
        let vis_bot = scroll_y + view_h + 420.0;

        let mut est_y = 0.0f32;
        let pack_elements: Vec<AnyElement> = packs
            .iter()
            .enumerate()
            .map(|(pack_idx, pack)| {
                let pack_h_est = if is_matrix {
                    let max_col = ROLES_FIVE
                        .iter()
                        .map(|&r| pack.entries.iter().filter(|e| e.entry.role == Some(r)).count())
                        .max()
                        .unwrap_or(1)
                        .max(1);
                    (max_col as f32) * 54.0 + 18.0
                } else {
                    let rows = pack.entries.len().div_ceil(m.free_cols).max(1);
                    (rows as f32) * 54.0 + 22.0
                };
                let pack_top = est_y;
                let pack_bot = est_y + pack_h_est;
                est_y = pack_bot;
                let request_icons = pack_bot >= vis_top && pack_top <= vis_bot;

                let tone_hex = tier_hex(pack.tier);
                let tone = c(tone_hex);
                let is_last = pack_idx + 1 == packs.len();

                let rail_label: AnyElement = if pack.tier == Tier::SPlus {
                    div()
                        .flex()
                        .items_start()
                        .font_family(FONT_DISPLAY)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(28.0))
                        .line_height(px(28.0))
                        .text_color(tone)
                        .child("S")
                        .child(
                            div()
                                .text_size(px(19.0))
                                .line_height(px(19.0))
                                .ml(px(1.0))
                                .child("+"),
                        )
                        .into_any_element()
                } else {
                    div()
                        .font_family(FONT_DISPLAY)
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_size(px(28.0))
                        .line_height(px(28.0))
                        .text_color(tone)
                        .child(tier_label(pack.tier))
                        .into_any_element()
                };

                let body: AnyElement = if is_matrix {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_stretch()
                        .children(ROLES_FIVE.into_iter().enumerate().map(|(col_ix, role)| {
                            let col_entries: Vec<&RankedEntry> = pack
                                .entries
                                .iter()
                                .filter(|e| e.entry.role == Some(role))
                                .collect();
                            let col_hovered = hovered_col == Some(col_ix);

                            div()
                                .flex_1()
                                .min_w_0()
                                .px(px(6.0))
                                .py(px(8.0))
                                .when(col_ix > 0, |el| el.border_l_1().border_color(border_seam()))
                                .when(col_hovered, |el| el.bg(c_alpha(ACCENT_ICE, 0.035)))
                                .flex()
                                .flex_col()
                                .justify_start()
                                .gap(px(4.0))
                                .children(if col_entries.is_empty() {
                                    vec![
                                        div()
                                            .w_full()
                                            .flex()
                                            .justify_center()
                                            .text_color(c(TEXT_LOW))
                                            .opacity(0.55)
                                            .child("–")
                                            .into_any_element(),
                                    ]
                                } else {
                                    col_entries
                                        .into_iter()
                                        .map(|re| {
                                            self.tl_render_board_tile(
                                                re,
                                                pack.tier,
                                                m,
                                                Some(col_ix),
                                                request_icons,
                                                cx,
                                            )
                                        })
                                        .collect()
                                })
                        }))
                        .into_any_element()
                } else {
                    let chunks: Vec<&[RankedEntry]> = pack.entries.chunks(m.free_cols).collect();
                    div()
                        .flex_1()
                        .min_w_0()
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .children(chunks.into_iter().map(|chunk| {
                            let pad_slots = m.free_cols.saturating_sub(chunk.len());
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .children(chunk.iter().map(|re| {
                                    div().flex_1().min_w_0().child(self.tl_render_board_tile(
                                        re,
                                        pack.tier,
                                        m,
                                        None,
                                        request_icons,
                                        cx,
                                    ))
                                }))
                                .children((0..pad_slots).map(|_| div().flex_1().min_w_0()))
                        }))
                        .into_any_element()
                };

                div()
                    .w_full()
                    .flex()
                    .items_stretch()
                    .bg(white_a(0.015))
                    .border_b_1()
                    .border_color(border_line())
                    .when(is_last, |el| el.rounded_b(px(9.0)).overflow_hidden())
                    .child(
                        div()
                            .relative()
                            .w(px(m.side))
                            .min_h(px(m.row_h))
                            .flex_shrink_0()
                            .overflow_hidden()
                            .bg(c_alpha(tone_hex, 0.055))
                            .border_r_1()
                            .border_color(border_seam())
                            .pt(px(16.0))
                            .flex()
                            .items_start()
                            .justify_center()
                            .child(
                                img(tier_cell_dither_image(tone_hex))
                                    .absolute()
                                    .inset_0()
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(px(2.0))
                                    .bg(c_alpha(tone_hex, 0.70)),
                            )
                            .child(rail_label),
                    )
                    .child(body)
                    .into_any_element()
            })
            .collect();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .mx(px(m.pad))
            .flex()
            .flex_col()
            .when(self.tl_model.loading && !self.tl_model.entries.is_empty(), |el| {
                el.opacity(0.65)
            })
            .when(is_matrix, |el| el.child(self.tl_render_board_matrix_header(m, cx)))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        div()
                            .id("board-scroll-region")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.tl_board_scroll)
                            .flex()
                            .flex_col()
                            .when(!is_matrix, |el| {
                                el.rounded_t(px(9.0)).border_t_1().border_color(border_line())
                            })
                            .children(pack_elements),
                    )
                    .child(Scrollbar::vertical(&self.tl_board_scroll)),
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
                .child("Loading tier list…")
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
