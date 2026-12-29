use super::*;

impl DiffDesktopShell {
    pub(super) fn tl_render_masthead(
        &self,
        m: LayoutMetrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                div().absolute().inset_0().overflow_hidden().child(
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
                    .border_color(if is_open {
                        white_a(0.19)
                    } else {
                        white_a(0.11)
                    })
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
                        this.tl_model.open_menu = if this.tl_model.open_menu == Some(OpenMenu::Mode)
                        {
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
                                    .when(selected, |r| {
                                        r.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY))
                                    })
                                    .when(!selected, |r| {
                                        r.text_color(c(TEXT_SECONDARY)).hover(|s| {
                                            s.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY))
                                        })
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
                    .border_color(if is_open {
                        white_a(0.19)
                    } else {
                        white_a(0.11)
                    })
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
                        this.tl_model.open_menu = if this.tl_model.open_menu == Some(OpenMenu::Rank)
                        {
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
                                    .when(selected, |r| {
                                        r.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY))
                                    })
                                    .when(!selected, |r| {
                                        r.text_color(c(TEXT_SECONDARY)).hover(|s| {
                                            s.bg(c(SURFACE_3)).text_color(c(TEXT_PRIMARY))
                                        })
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

    pub(super) fn tl_render_toolbar(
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
        let search_focused = self
            .tl_search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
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
                            .px(if m.compact_segments {
                                px(8.0)
                            } else {
                                px(12.0)
                            })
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
                                this.tl_model
                                    .set_view_style(ViewStyle::Board, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(svg().path("diff/icon-board.svg").size(px(14.0)).text_color(
                                if view_style == ViewStyle::Board {
                                    c(SURFACE_0)
                                } else {
                                    c(0x9798a4)
                                },
                            ))
                            .when(!m.compact_segments, |b| b.child("Board")),
                    )
                    .child(
                        div()
                            .id("view-table-btn")
                            .h(px(28.0))
                            .px(if m.compact_segments {
                                px(8.0)
                            } else {
                                px(12.0)
                            })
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
                                this.tl_model
                                    .set_view_style(ViewStyle::Table, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(svg().path("diff/icon-table.svg").size(px(14.0)).text_color(
                                if view_style == ViewStyle::Table {
                                    c(SURFACE_0)
                                } else {
                                    c(0x9798a4)
                                },
                            ))
                            .when(!m.compact_segments, |b| b.child("Table")),
                    ),
            )
            .when(is_ranked && !is_matrix, |el| {
                el.child(div().flex().items_center().gap(px(4.0)).children(
                    ROLES_ALL.into_iter().map(|role_opt| {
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
                                    .text_color(if active { c(TEXT_PRIMARY) } else { c(0x9798a4) })
                                    .into_any_element(),
                            })
                    }),
                ))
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
}
