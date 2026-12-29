use super::*;

impl DiffDesktopShell {
    pub(super) fn tl_render_masthead(
        &self,
        m: LayoutMetrics,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let title_sz = if m.width <= 693.0 {
            32.0
        } else if m.width <= 1010.0 {
            38.0
        } else if m.width < 1400.0 {
            46.0
        } else {
            54.0
        };

        div()
            .relative()
            .h(px(m.mast_h))
            .w_full()
            .flex_shrink_0()
            .px(px(m.pad))
            .flex()
            .items_center()
            // Quiet left title column sitting directly over the Bayer-dithered `#0B1917` region
            // of the unified 800x382 Patyna canvas
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .font_family(FONT_MONO)
                            .text_size(px(11.5))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(c(PATYNA_ACCENT))
                                    .child("//"),
                            )
                            .child(
                                div()
                                    .text_color(c(PATYNA_TEXT_SECONDARY))
                                    .child(format!("PATCH {}", self.catalog.patch)),
                            ),
                    )
                    .child(
                        div()
                            .font_family(FONT_DISPLAY)
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_size(px(title_sz))
                            .line_height(px(title_sz))
                            .text_color(c(PATYNA_TEXT_PRIMARY))
                            .child("Tier List"),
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
                    .rounded(px(6.0))
                    .bg(if is_open {
                        c(PATYNA_HOVER)
                    } else {
                        c(PATYNA_SURFACE)
                    })
                    .border_1()
                    .border_color(if is_open {
                        c(PATYNA_ACCENT)
                    } else {
                        patyna_border()
                    })
                    .hover(|s| s.bg(c(PATYNA_HOVER)).border_color(patyna_frame()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(PATYNA_TEXT_PRIMARY))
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
                            .text_color(c(PATYNA_TEXT_SECONDARY)),
                    )
                    .child(mode_label(active_mode))
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(13.0))
                            .ml(px(3.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY)),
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
                            .rounded(px(10.0))
                            .bg(c(PATYNA_RAISED))
                            .border_1()
                            .border_color(patyna_frame())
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
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(selected, |r| {
                                        r.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_TEXT_PRIMARY))
                                    })
                                    .when(!selected, |r| {
                                        r.text_color(c(PATYNA_TEXT_SECONDARY)).hover(|s| {
                                            s.bg(c(PATYNA_SURFACE))
                                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                        })
                                    })
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.tl_handle_mode_select(mode, window, cx);
                                    }))
                                    .child(
                                        svg().path(mode_icon_path(mode)).size(px(15.0)).text_color(
                                            if selected {
                                                c(PATYNA_ACCENT)
                                            } else {
                                                c(PATYNA_TEXT_SECONDARY)
                                            },
                                        ),
                                    )
                                    .child(div().flex_1().child(mode_label(mode)))
                                    .when(selected, |r| {
                                        r.child(
                                            svg()
                                                .path("diff/icon-check.svg")
                                                .size(px(14.0))
                                                .text_color(c(PATYNA_ACCENT)),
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
                    .rounded(px(6.0))
                    .bg(if is_open {
                        c(PATYNA_HOVER)
                    } else {
                        c(PATYNA_SURFACE)
                    })
                    .border_1()
                    .border_color(if is_open {
                        c(PATYNA_ACCENT)
                    } else {
                        patyna_border()
                    })
                    .hover(|s| s.bg(c(PATYNA_HOVER)).border_color(patyna_frame()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.5))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(c(PATYNA_TEXT_PRIMARY))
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
                            .size(px(17.0))
                            .text_color(rank_crest_color(active_rank)),
                    )
                    .child(rank_label(active_rank))
                    .child(
                        svg()
                            .path("diff/icon-chevron-down.svg")
                            .size(px(13.0))
                            .ml(px(3.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY)),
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
                            .rounded(px(10.0))
                            .bg(c(PATYNA_RAISED))
                            .border_1()
                            .border_color(patyna_frame())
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
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .text_size(px(12.0))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .when(selected, |r| {
                                        r.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_TEXT_PRIMARY))
                                    })
                                    .when(!selected, |r| {
                                        r.text_color(c(PATYNA_TEXT_SECONDARY)).hover(|s| {
                                            s.bg(c(PATYNA_SURFACE))
                                                .text_color(c(PATYNA_TEXT_PRIMARY))
                                        })
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.tl_handle_rank_select(rank, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path(rank_crest_path(rank))
                                            .size(px(17.0))
                                            .text_color(rank_crest_color(rank)),
                                    )
                                    .child(div().flex_1().child(label))
                                    .when(selected, |r| {
                                        r.child(
                                            svg()
                                                .path("diff/icon-check.svg")
                                                .size(px(14.0))
                                                .text_color(c(PATYNA_ACCENT)),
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
        let active_mode = self.tl_model.mode;
        let active_rank = self.tl_model.rank;
        let open_menu = self.tl_model.open_menu;
        let active_role = self.tl_model.role;
        let active_tier = self.tl_model.tier;
        let has_search = !self.tl_model.search.is_empty();
        let row_count = self.tl_model.rows.len();
        let search_focused = self
            .tl_search_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let show_roles_inline = is_ranked;
        let compact_roles = show_roles_inline && m.width < 1140.0;
        let search_w = if m.width <= 693.0 {
            136.0
        } else if m.width <= 1010.0 || (show_roles_inline && m.width < 1120.0) {
            212.0
        } else {
            232.0
        };
        let show_entry_meta = m.width >= 1040.0 && (!show_roles_inline || m.width >= 1220.0);

        div()
            .min_h(px(54.0))
            .w_full()
            .flex_shrink_0()
            .px(px(14.0))
            .py(px(9.0))
            .rounded_t(px(7.0))
            .bg(c(PATYNA_RAISED))
            .border_b_1()
            .border_color(patyna_border())
            .flex()
            .items_center()
            .gap(if compact_roles { px(6.0) } else { px(8.0) })
            // Mode & Rank dropdowns (matching patyna-live / patyna-table filter bar)
            .child(self.tl_render_mode_selector(active_mode, open_menu, cx))
            .when(is_ranked, |el| {
                el.child(self.tl_render_rank_selector(active_rank, open_menu, cx))
            })
            // Active Tier filter pill (click to clear and show all tiers)
            .when_some(active_tier, |el, t| {
                let tone = patyna_tier_hex(t);
                el.child(
                    div()
                        .id("active-tier-pill")
                        .h(px(30.0))
                        .px(px(9.0))
                        .rounded(px(6.0))
                        .bg(c_alpha(tone, 0.14))
                        .border_1()
                        .border_color(c_alpha(tone, 0.55))
                        .cursor_pointer()
                        .hover(move |s| s.bg(c_alpha(tone, 0.24)))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .font_family(FONT_MONO)
                        .text_size(px(11.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c(tone))
                        .tooltip(|window, cx| {
                            Tooltip::element(|_, _| {
                                tooltip_card("Clear tier filter".into(), None, None, None)
                            })
                            .build(window, cx)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tl_model.select_tier(None, &this.catalog);
                            this.reset_tl_scroll();
                            cx.notify();
                        }))
                        .child(format!("TIER {}", tier_label(t)))
                        .child(
                            svg()
                                .path("diff/icon-x.svg")
                                .size(px(12.0))
                                .text_color(c(tone)),
                        ),
                )
            })
            // Entry count divider
            .when(show_entry_meta, |el| {
                el.child(
                    div()
                        .ml(px(4.0))
                        .pl(px(12.0))
                        .h(px(20.0))
                        .border_l_1()
                        .border_color(patyna_border())
                        .flex()
                        .items_center()
                        .font_family(FONT_MONO)
                        .text_size(px(11.0))
                        .text_color(c(PATYNA_TEXT_SECONDARY))
                        .child(format!("{row_count} ENTRIES")),
                )
            })
            // Role filter strip (shown in Table or single-role Ranked view)
            .when(show_roles_inline, |el| {
                el.child(
                    div()
                        .ml(px(2.0))
                        .pl(px(8.0))
                        .border_l_1()
                        .border_color(patyna_border())
                        .flex()
                        .items_center()
                        .gap(px(3.0))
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
                                .when(role_opt.is_none(), |b| {
                                    if compact_roles {
                                        b.px(px(9.0))
                                    } else {
                                        b.px(px(11.0)).mr(px(2.0))
                                    }
                                })
                                .when(role_opt.is_some(), |b| {
                                    b.w(if compact_roles { px(32.0) } else { px(36.0) })
                                })
                                .rounded(px(6.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .text_size(px(12.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .when(active, |b| {
                                    b.bg(c(PATYNA_SURFACE))
                                        .border_1()
                                        .border_color(c_alpha(PATYNA_ACCENT, 0.45))
                                        .text_color(c(PATYNA_TEXT_PRIMARY))
                                })
                                .when(!active, |b| {
                                    b.text_color(c(PATYNA_TEXT_SECONDARY)).hover(|s| {
                                        s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_TEXT_PRIMARY))
                                    })
                                })
                                .tooltip(move |window, cx| {
                                    Tooltip::element(move |_, _| {
                                        tooltip_card(tip.to_string(), None, None, None)
                                    })
                                    .build(window, cx)
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let next =
                                        if role_opt.is_some() && this.tl_model.role == role_opt {
                                            None
                                        } else {
                                            role_opt
                                        };
                                    this.tl_model.select_role(next, &this.catalog);
                                    this.reset_tl_scroll();
                                    cx.notify();
                                }))
                                .child(match role_opt {
                                    None => div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            svg()
                                                .path("diff/icon-layers.svg")
                                                .size(px(14.0))
                                                .text_color(if active {
                                                    c(PATYNA_ACCENT)
                                                } else {
                                                    c(PATYNA_TEXT_SECONDARY)
                                                }),
                                        )
                                        .when(!compact_roles, |b| b.child("All"))
                                        .into_any_element(),
                                    Some(r) => svg()
                                        .path(role_icon_path(r))
                                        .size(px(17.0))
                                        .text_color(if active {
                                            c(PATYNA_ACCENT)
                                        } else {
                                            c(PATYNA_TEXT_SECONDARY)
                                        })
                                        .into_any_element(),
                                })
                        })),
                )
            })
            .child(div().flex_1())
            // Search input (Patyna coal field + mint focus ring + `/` badge)
            .child(
                div()
                    .w(px(search_w))
                    .h(px(34.0))
                    .pl(px(10.0))
                    .pr(px(7.0))
                    .rounded(px(6.0))
                    .bg(c(PATYNA_COAL))
                    .border_1()
                    .border_color(if search_focused {
                        c(PATYNA_ACCENT)
                    } else {
                        patyna_border()
                    })
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .child(
                        svg()
                            .path("diff/icon-search.svg")
                            .size(px(14.0))
                            .flex_shrink_0()
                            .text_color(c(PATYNA_TEXT_SECONDARY)),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.tl_search_input)
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false)
                                .h(px(28.0)),
                        ),
                    )
                    .child(if has_search {
                        div()
                            .id("search-clear-btn")
                            .p(px(3.0))
                            .rounded(px(4.0))
                            .hover(|s| s.bg(c(PATYNA_SURFACE)))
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
                                    .text_color(c(PATYNA_TEXT_SECONDARY)),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .w(px(18.0))
                            .h(px(19.0))
                            .rounded(px(4.0))
                            .bg(c(PATYNA_RAISED))
                            .border_1()
                            .border_color(patyna_frame())
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_family(FONT_MONO)
                            .text_size(px(11.0))
                            .text_color(c(PATYNA_TEXT_SECONDARY))
                            .child("/")
                            .into_any_element()
                    }),
            )
            // Board | Table segmented view toggle (matching patyna-live / patyna-table)
            .child(
                div()
                    .p(px(3.0))
                    .rounded(px(6.0))
                    .bg(c(PATYNA_COAL))
                    .border_1()
                    .border_color(patyna_border())
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        div()
                            .id("view-board-btn")
                            .h(px(26.0))
                            .px(if m.compact_segments {
                                px(8.0)
                            } else {
                                px(11.0)
                            })
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .when(view_style == ViewStyle::Board, |b| {
                                b.bg(c(PATYNA_TEXT_PRIMARY))
                                    .text_color(c(PATYNA_BASE))
                                    .font_weight(gpui::FontWeight::BOLD)
                            })
                            .when(view_style != ViewStyle::Board, |b| {
                                b.text_color(c(PATYNA_TEXT_SECONDARY))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .hover(|s| {
                                        s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_TEXT_PRIMARY))
                                    })
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tl_model
                                    .set_view_style(ViewStyle::Board, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(svg().path("diff/icon-board.svg").size(px(13.5)).text_color(
                                if view_style == ViewStyle::Board {
                                    c(PATYNA_BASE)
                                } else {
                                    c(PATYNA_TEXT_SECONDARY)
                                },
                            ))
                            .when(!m.compact_segments, |b| b.child("Board")),
                    )
                    .child(
                        div()
                            .id("view-table-btn")
                            .h(px(26.0))
                            .px(if m.compact_segments {
                                px(8.0)
                            } else {
                                px(11.0)
                            })
                            .rounded(px(4.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .text_size(px(12.0))
                            .when(view_style == ViewStyle::Table, |b| {
                                b.bg(c(PATYNA_TEXT_PRIMARY))
                                    .text_color(c(PATYNA_BASE))
                                    .font_weight(gpui::FontWeight::BOLD)
                            })
                            .when(view_style != ViewStyle::Table, |b| {
                                b.text_color(c(PATYNA_TEXT_SECONDARY))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .hover(|s| {
                                        s.bg(c(PATYNA_SURFACE)).text_color(c(PATYNA_TEXT_PRIMARY))
                                    })
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tl_model
                                    .set_view_style(ViewStyle::Table, &this.catalog);
                                this.reset_tl_scroll();
                                cx.notify();
                            }))
                            .child(svg().path("diff/icon-table.svg").size(px(13.5)).text_color(
                                if view_style == ViewStyle::Table {
                                    c(PATYNA_BASE)
                                } else {
                                    c(PATYNA_TEXT_SECONDARY)
                                },
                            ))
                            .when(!m.compact_segments, |b| b.child("Table")),
                    ),
            )
            .into_any_element()
    }
}
