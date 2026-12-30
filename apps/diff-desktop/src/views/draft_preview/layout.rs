use super::*;
use crate::data::{ROLES_FIVE, role_icon_path};
use gpui::{Div, FontWeight, MouseButton, img, linear_color_stop, linear_gradient, svg};

pub(super) const BLUE: u32 = 0x8acaff;
pub(super) const RED: u32 = 0xffaa90;
pub(super) fn symbol(path: &'static str, size: f32, tint: u32) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size))
        .text_color(c(tint))
        .flex_shrink_0()
}
pub(super) fn wash(angle: f32, tint: u32, opacity: f32) -> gpui::Background {
    linear_gradient(
        angle,
        linear_color_stop(c_alpha(tint, opacity), 0.),
        linear_color_stop(c_alpha(tint, 0.), 1.),
    )
}
pub(super) fn row() -> Div {
    div().flex().items_center().gap(px(8.))
}
pub(super) fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
pub(super) fn text(value: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(c(color))
        .font_weight(FontWeight::SEMIBOLD)
        .child(value.into())
}
pub(super) fn number(value: impl Into<SharedString>, size: f32, color: u32) -> Div {
    text(value, size, color).font_family(FONT_MONO)
}
pub(super) fn title(value: impl Into<SharedString>) -> Div {
    text(value, 18., PATYNA_TEXT_PRIMARY)
        .font_family(FONT_DISPLAY)
        .font_weight(FontWeight::BOLD)
}
pub(super) fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    cx: &mut Context<Preview>,
    run: impl Fn(&mut Preview, &mut Context<Preview>) + 'static,
) -> gpui::Stateful<Div> {
    let tab = match id {
        "draft" => Some("diff/icon-swords.svg"),
        "builds" => Some("diff/icon-layers.svg"),
        "items" => Some("diff/icon-anvil.svg"),
        _ => None,
    };
    let tint = if active {
        PATYNA_ACCENT
    } else {
        PATYNA_TEXT_SECONDARY
    };
    row()
        .id(id)
        .cursor_pointer()
        .h(px(if tab.is_some() { 40. } else { 30. }))
        .px(px(if tab.is_some() { 13. } else { 9. }))
        .justify_center()
        .when_some(tab, |el, icon| {
            el.border_b_2()
                .border_color(c_alpha(PATYNA_ACCENT, if active { 1. } else { 0. }))
                .child(symbol(icon, 16., tint))
                .when(active, |el| el.bg(wash(0., PATYNA_ACCENT, 0.12)))
        })
        .when(tab.is_none(), |el| {
            el.rounded(px(6.))
                .when(active, |el| el.bg(c_alpha(PATYNA_ACCENT, 0.12)))
                .when(id == "advance" || id == "rival" || id == "preview", |el| {
                    el.bg(c(PATYNA_SURFACE))
                        .border_1()
                        .border_color(border_line())
                })
        })
        .hover(|s| s.bg(c(PATYNA_HOVER)))
        .on_click(cx.listener(move |p, _, _, cx| {
            run(p, cx);
            cx.notify()
        }))
        .child(text(label, if tab.is_some() { 14. } else { 12. }, tint))
}

impl Preview {
    pub(super) fn choose_preset(&mut self, counter: bool, cx: &mut Context<Self>) {
        if self.counter != counter {
            self.save(cx);
            self.counter = counter;
            self.load(cx);
            self.scroll = ScrollHandle::new();
        }
    }
    pub(super) fn switch_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
        self.builds = tab != 0;
        self.shell.update(cx, |s, _| {
            s.draft_setup_tab = if tab == 2 {
                DraftSetupTab::Items
            } else {
                DraftSetupTab::Overview
            };
            s.champ_skill_popup_hovered = false;
            s.champ_skill_popup_pinned = false;
        });
        self.scroll = ScrollHandle::new();
    }
    fn demo(&self, cx: &mut Context<Self>) -> Div {
        row()
            .h(px(50.))
            .flex_shrink_0()
            .gap(px(3.))
            .child(
                title("diff")
                    .text_size(px(23.))
                    .text_color(c(PATYNA_ACCENT)),
            )
            .child(number("DEMO", 10., PATYNA_TEXT_MUTED).mx(px(7.)))
            .child(div().w(px(1.)).h(px(16.)).mr(px(6.)).bg(border_high()))
            .children(Stage::ALL.map(|stage| {
                button(
                    stage.label(),
                    stage.label(),
                    self.lobby.stage == stage,
                    cx,
                    move |p, cx| p.stage(Some(stage), cx),
                )
            }))
            .child(div().flex_1())
            .child(button(
                "advance",
                match self.lobby.stage {
                    Stage::Game => "Restart",
                    Stage::First | Stage::Late if !self.lobby.locked => "Lock & advance →",
                    Stage::Final => "Start game →",
                    _ => "Next picks →",
                },
                false,
                cx,
                |p, cx| p.stage(None, cx),
            ))
    }
    fn damage(&self, red: bool) -> Div {
        let side = usize::from(red);
        let ids = self.lobby.teams()[side]
            .into_iter()
            .filter(|&id| id != 0)
            .map(ChampionId)
            .collect::<Vec<_>>();
        let tint = if red { RED } else { BLUE };
        let line = row()
            .gap(px(7.))
            .child(symbol("diff/icon-swords.svg", 15., tint))
            .child(text(
                if red { "Enemies" } else { "Allies" },
                14.,
                PATYNA_TEXT_PRIMARY,
            ))
            .child(number(
                format!("{}/5", ids.len()),
                11.,
                PATYNA_TEXT_SECONDARY,
            ));
        let panel = col().flex_1().gap(px(7.)).child(line);
        if ids.is_empty() {
            return panel
                .child(row().gap(px(3.)).children(
                    (0..5).map(|_| div().flex_1().h(px(5.)).bg(white_a(0.10)).rounded(px(1.))),
                ))
                .child(text("Waiting for picks", 11., PATYNA_TEXT_SECONDARY));
        }
        let d = diff_core::compute_damage_profile(&ids, &self.catalog);
        let ad = d.physical_pct.round();
        let ap = d.magic_pct.round();
        let mut split = row()
            .h(px(5.))
            .rounded(px(3.))
            .gap(px(2.))
            .overflow_hidden();
        let mut legend = row().justify_between();
        for (label, pct, color) in [
            ("AD", ad, RED),
            ("AP", ap, 0xadb5ff),
            ("True", 100. - ad - ap, PATYNA_TEXT_NUM),
        ] {
            split = split.child(div().h_full().w(relative(pct / 100.)).bg(c(color)));
            legend = legend.child(number(format!("{pct:.0}% {label}"), 11., color));
        }

        panel.child(split).child(legend)
    }
    fn status(&self, cx: &Context<Self>) -> Div {
        let l = self.lobby;
        let heading = match l.stage {
            Stage::Bans => "Your ban",
            Stage::First => "First pick",
            Stage::Final => "Final draft",
            Stage::Game => "At lock-in",
            _ if l.locked => "Draft in progress",
            _ => "Your pick",
        };
        let stage = match l.current() {
            None if l.count() == 0 => "No picks yet · No team estimate".to_string(),
            None => "1/10 locked · Waiting for opponents".into(),
            Some(_) if l.stage == Stage::Game => "Pre-game win estimate".into(),
            Some(_) if l.stage == Stage::Final => "10/10 locked · Win estimate".into(),
            Some(_) => format!("{}/10 locked · Est. win chance", l.count()),
        };
        let score = |enemy: bool| {
            let tint = if enemy { RED } else { BLUE };
            let odds = l.current().map(|p| if enemy { 100. - p } else { p });
            col()
                .w(px(112.))
                .items_center()
                .justify_center()
                .gap(px(1.))
                .child(
                    title(odds.map_or_else(|| "—".into(), |v| format!("{v:.1}%")))
                        .text_size(px(32.))
                        .text_color(c(tint)),
                )
                .child(number(
                    if enemy { "ENEMIES" } else { "ALLIES" },
                    10.,
                    PATYNA_TEXT_SECONDARY,
                ))
        };
        let center = col()
            .w(px(278.))
            .items_center()
            .gap(px(5.))
            .child(title(heading).text_size(px(23.)))
            .child(text(stage, 12., PATYNA_TEXT_NUM))
            .child(row().gap(px(4.)).mt(px(3.)).children((0..10).map(|n| {
                div()
                    .h(px(3.))
                    .w(px(14.))
                    .rounded(px(1.))
                    .bg(if n < l.count() {
                        c(PATYNA_ACCENT)
                    } else {
                        white_a(0.22)
                    })
            })));
        let art = div()
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .overflow_hidden()
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .w(px(736.))
                    .h_full()
                    .child(
                        img(self.shell.read(cx).scene.rift.clone())
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(gpui::ObjectFit::Fill),
                    )
                    .child(div().absolute().inset_0().bg(c_alpha(PATYNA_COAL, 0.37)))
                    .child(div().absolute().inset_0().bg(wash(0., PATYNA_COAL, 0.5)))
                    .child(div().absolute().left_0().w(px(224.)).h_full().bg(wash(
                        90.,
                        PATYNA_RAISED,
                        1.,
                    )))
                    .child(div().absolute().right_0().w(px(224.)).h_full().bg(wash(
                        270.,
                        PATYNA_RAISED,
                        1.,
                    ))),
            );
        row()
            .relative()
            .h(px(102.))
            .flex_shrink_0()
            .gap(px(18.))
            .px(px(22.))
            .rounded(px(12.))
            .overflow_hidden()
            .border_1()
            .border_color(patyna_frame())
            .bg(c(PATYNA_RAISED))
            .child(art)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w(relative(0.30))
                    .h_full()
                    .bg(wash(90., BLUE, 0.13)),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .w(relative(0.30))
                    .h_full()
                    .bg(wash(270., RED, 0.13)),
            )
            .child(self.damage(false))
            .child(score(false))
            .child(center)
            .child(score(true))
            .child(self.damage(true))
    }
    fn rail(&self, red: bool, width: f32, cx: &Context<Self>) -> Div {
        let small = width < 120.;
        let l = self.lobby;
        let team = l.teams()[usize::from(red)];
        let bans = if red {
            [777, 12, 92, 22, 238]
        } else {
            [PICKS[l.banned].id, 89, 122, 24, 3]
        };
        let side = if red { RED } else { BLUE };
        let angle = if red { 270. } else { 90. };
        let mut rail = col()
            .w(px(width))
            .flex_shrink_0()
            .rounded(px(9.))
            .overflow_hidden()
            .bg(c(PATYNA_RAISED))
            .border_1()
            .border_color(c_alpha(side, 0.22));
        for (i, id) in team.into_iter().enumerate() {
            let mine = !red && i == 2;
            let name = if id == 0 && mine {
                "Your pick".into()
            } else {
                self.name(id, cx)
            };
            let role = ["TOP", "JUNGLE", "MID", "BOT", "SUPPORT"][i];
            let tint = if mine { PATYNA_ACCENT } else { side };
            let role_path = role_icon_path(ROLES_FIVE[i]);
            let slot = row()
                .relative()
                .flex_1()
                .min_h_0()
                .border_b_1()
                .border_color(border_line())
                .px(px(if small { 3. } else { 10. }))
                .gap(px(if small { 3. } else { 9. }))
                .bg(wash(
                    angle,
                    tint,
                    if mine {
                        0.20
                    } else if id != 0 {
                        0.085
                    } else {
                        0.02
                    },
                ))
                .when(small, |el| el.flex_col().justify_center())
                .when(mine, |el| {
                    el.child(
                        img(diff_graphics::accent_dither_overlay_image(
                            PATYNA_ACCENT,
                            true,
                        ))
                        .absolute()
                        .top_0()
                        .right_0()
                        .w_full()
                        .h_full()
                        .object_fit(gpui::ObjectFit::Fill)
                        .opacity(0.65),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .h(relative(0.65))
                            .w(px(3.))
                            .rounded_r(px(3.))
                            .bg(c(tint)),
                    )
                });
            let sz = if small {
                24.
            } else if width > 180. {
                52.
            } else {
                44.
            };
            let portrait = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .size(px(sz + 6.))
                .border_1()
                .border_color(c_alpha(
                    tint,
                    if mine {
                        0.86
                    } else if id == 0 {
                        0.15
                    } else {
                        0.38
                    },
                ))
                .bg(c_alpha(PATYNA_COAL, 0.7))
                .when(id == 0, |el| el.child(symbol(role_path, sz * 0.52, tint)))
                .when(id != 0, |el| el.child(self.icon(id, sz, cx)));
            let caption = text(
                name,
                if small { 11.5 } else { 14. },
                if id == 0 {
                    PATYNA_TEXT_SECONDARY
                } else {
                    PATYNA_TEXT_PRIMARY
                },
            )
            .truncate();
            let slot = if small {
                slot.child(row().gap(px(4.)).child(portrait).child(number(
                    if mine { "YOU" } else { role },
                    9.,
                    tint,
                )))
                .child(caption)
            } else {
                let desc = col()
                    .flex_1()
                    .gap(px(4.))
                    .when(red, |el| el.items_end())
                    .child(
                        row()
                            .gap(px(4.))
                            .child(symbol(role_path, 13., tint))
                            .child(number(if mine { "MID · YOU" } else { role }, 10., tint)),
                    )
                    .child(caption);
                if red {
                    slot.child(desc).child(portrait)
                } else {
                    slot.child(portrait).child(desc)
                }
            };
            rail = rail.child(slot);
        }
        if l.stage != Stage::Bans {
            rail =
                rail.child(
                    col()
                        .h(px(56.))
                        .items_center()
                        .justify_center()
                        .gap(px(5.))
                        .child(number("BANS", 10., PATYNA_TEXT_MUTED))
                        .child(row().gap(px(if small { 2. } else { 4. })).children(
                            bans.map(|n| self.icon(n, if small { 15. } else { 23. }, cx)),
                        )),
                );
        }
        rail
    }
    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let l = self.lobby;
        if l.stage == Stage::Bans {
            return row()
                .h(px(56.))
                .flex_shrink_0()
                .child(title("Ban suggestions"))
                .child(text("Mid · Ranked solo", 12., PATYNA_TEXT_SECONDARY));
        }
        let items = self.shell.read(cx).draft_setup_tab == DraftSetupTab::Items;
        let mut bar = row()
            .h(px(56.))
            .flex_shrink_0()
            .child(button(
                "draft",
                if l.locked { "Draft" } else { "Picks" },
                !self.builds,
                cx,
                |p, cx| p.switch_tab(0, cx),
            ))
            .child(button(
                "builds",
                "Builds",
                self.builds && !items,
                cx,
                |p, cx| p.switch_tab(1, cx),
            ))
            .child(button(
                "items",
                "Items",
                self.builds && items,
                cx,
                |p, cx| p.switch_tab(2, cx),
            ));
        if let Some(id) = l.opponent() {
            let opponent = self.name(id, cx);
            if self.builds && items {
                bar = bar.child(text(
                    if self.counter {
                        format!("vs {opponent}")
                    } else {
                        "Standard".into()
                    },
                    12.,
                    PATYNA_ACCENT,
                ))
            }
            if matches!(l.stage, Stage::Final | Stage::Game) {
                return bar.child(div().flex_1()).child(text(
                    format!("Mid vs {opponent}"),
                    12.,
                    PATYNA_TEXT_SECONDARY,
                ));
            }
            bar = bar.child(div().flex_1()).child(button(
                "rival",
                format!("Mid vs {opponent} ⇄"),
                false,
                cx,
                move |p, cx| {
                    p.save(cx);
                    p.lobby.rival ^= 1;
                    if p.counter {
                        p.load(cx);
                        p.shell.update(cx, |s, _| {
                            if items {
                                s.draft_setup_tab = DraftSetupTab::Items
                            }
                        })
                    }
                },
            ));
        } else {
            bar = bar.child(div().flex_1()).child(text(
                "Mid · Opponent unknown",
                12.,
                PATYNA_TEXT_SECONDARY,
            ));
        }
        bar
    }
    fn presets(&self, other: u32, cx: &mut Context<Self>) -> Div {
        let s = self.shell.read(cx);
        let mut line = row().h(px(60.)).pb(px(8.)).flex_shrink_0();
        for counter in [true, false] {
            let b = preset(self.lobby, &self.catalog.patch, counter);
            let name = if counter {
                format!("vs {}", self.name(other, cx))
            } else {
                "Standard".into()
            };
            let active = self.counter == counter;
            let rune = s.catalog.runes.get(&b.runes.selected_perk_ids[0]);
            let make_icon = |url: Option<&str>, name: &str| {
                game_icon(
                    &s.image_cache,
                    &s.rt,
                    url,
                    name,
                    24.,
                    4.,
                    c_alpha(PATYNA_COAL, 0.),
                    true,
                    true,
                )
            };
            let mut card = row()
                .flex_1()
                .h_full()
                .gap(px(7.))
                .px(px(11.))
                .rounded(px(7.))
                .border_1()
                .bg(c(PATYNA_RAISED))
                .when(active, |el| {
                    el.bg(linear_gradient(
                        90.,
                        linear_color_stop(c(PATYNA_SELECTED_ROW), 0.),
                        linear_color_stop(c(PATYNA_RAISED), 1.),
                    ))
                })
                .border_color(if active {
                    c_alpha(PATYNA_ACCENT, 0.65)
                } else {
                    patyna_border()
                })
                .child(
                    col()
                        .gap(px(1.))
                        .child(text(
                            name,
                            13.,
                            if active {
                                PATYNA_ACCENT
                            } else {
                                PATYNA_TEXT_PRIMARY
                            },
                        ))
                        .child(number(
                            format!("{} games", crate::data::fmt_int(b.analytics.total_games)),
                            10.,
                            PATYNA_TEXT_SECONDARY,
                        )),
                )
                .child(div().flex_1())
                .child(make_icon(rune.map(|r| r.icon_url.as_str()), "Rune"));
            for id in b.summoner_spells {
                let sp = s.catalog.summoner_spells.get(&id);
                card = card.child(make_icon(sp.map(|v| v.icon_url.as_str()), "Spell"))
            }
            card = card.child(div().w(px(1.)).h(px(23.)).bg(patyna_border()));
            for id in b.items.core {
                let item = s.catalog.items.get(&id);
                card = card.child(make_icon(item.map(|v| v.icon_url.as_str()), "Item"))
            }
            line = line.child(
                card.child(number(
                    format!("{:.1}% WR", b.win_rate),
                    11.,
                    PATYNA_TEXT_NUM,
                ))
                .id(if counter { "versus" } else { "general" })
                .cursor_pointer()
                .hover(|r| r.bg(c(PATYNA_HOVER)))
                .on_click(cx.listener(move |v, _, _, cx| {
                    v.choose_preset(counter, cx);
                    cx.notify()
                })),
            );
        }
        line
    }
    fn footer(&self, cx: &mut Context<Self>) -> Div {
        let l = self.lobby;
        let banning = l.stage == Stage::Bans;
        let i = if banning { l.banned } else { l.selected };
        let name = self.name(PICKS[i].id, cx);
        let mut bar = row()
            .flex_shrink_0()
            .h(px(62.))
            .gap(px(12.))
            .child(self.icon(PICKS[i].id, 36., cx))
            .child(col().child(title(name.clone())).child(number(
                if banning {
                    "BAN"
                } else if l.locked {
                    "LOCKED"
                } else {
                    "PREVIEW"
                },
                10.,
                PATYNA_TEXT_SECONDARY,
            )));
        if !l.locked
            && !banning
            && let (Some(before), Some(after)) = (l.current(), l.preview(i))
        {
            bar = bar.child(number(
                format!("With {name}   {after:.1}%  ({:+.1} pp)", after - before),
                12.,
                if after > before { PATYNA_ACCENT } else { RED },
            ));
        }
        bar = bar.child(div().flex_1());
        if self.builds {
            let dirty = !self.shell.read(cx).champ_undo_stack.is_empty();
            if dirty {
                bar = bar.child(button("undo", "Undo", false, cx, |p, cx| {
                    p.shell.update(cx, |s, cx| {
                        s.champ_undo(cx);
                        s.draft_sheet_synced = false
                    })
                }))
            }
            if !self.shell.read(cx).champ_redo_stack.is_empty() {
                bar = bar.child(button("redo", "Redo", false, cx, |p, cx| {
                    p.shell.update(cx, |s, cx| {
                        s.champ_redo(cx);
                        s.draft_sheet_synced = false
                    })
                }))
            }
        }
        if !l.locked {
            if !self.builds && !banning {
                bar = bar.child(button("preview", "Preview build", false, cx, |p, cx| {
                    p.switch_tab(1, cx)
                }))
            }
            let label = if banning {
                format!("Ban {name}")
            } else {
                format!("Lock in {name}")
            };
            bar = bar.child(primary("lock", label, cx, |p, cx| {
                if p.lobby.stage == Stage::Mid {
                    p.lobby.locked = true;
                    p.switch_tab(1, cx)
                } else {
                    p.stage(None, cx)
                }
            }));
        } else if l.stage == Stage::Game {
            bar = bar.child(text(
                "Draft saved · Match in progress",
                12.,
                PATYNA_TEXT_SECONDARY,
            ));
        } else if self.builds {
            let synced = self.shell.read(cx).draft_sheet_synced;
            bar = bar.child(primary(
                "sync",
                if synced {
                    "Synced · Demo"
                } else {
                    "Sync build"
                },
                cx,
                |p, cx| p.shell.update(cx, |s, _| s.draft_sheet_synced = true),
            ));
        } else {
            bar = bar.child(primary("my-build", "My build →", cx, |p, cx| {
                p.switch_tab(1, cx)
            }))
        }
        bar
    }
}

fn primary(
    id: &'static str,
    label: impl Into<SharedString>,
    cx: &mut Context<Preview>,
    run: impl Fn(&mut Preview, &mut Context<Preview>) + 'static,
) -> impl IntoElement {
    row()
        .id(id)
        .h(px(38.))
        .px(px(19.))
        .rounded(px(6.))
        .cursor_pointer()
        .bg(c(PATYNA_ACCENT))
        .border_1()
        .border_color(white_a(0.24))
        .hover(|s| s.opacity(0.9))
        .on_click(cx.listener(move |p, _, _, cx| {
            run(p, cx);
            cx.notify()
        }))
        .child(text(label, 13., PATYNA_COAL).font_weight(FontWeight::BOLD))
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let w = f32::from(window.viewport_size().width);
        if self.production_view {
            return div()
                .size_full()
                .font_family(FONT_SANS)
                .child(self.shell.update(cx, |s, cx| {
                    s.last_width = w;
                    s.render_draft_screen(cx)
                }));
        }
        let small = w < 1230.;
        let padding = if small {
            8.
        } else {
            ((w - 1640.) / 2.).max(20.)
        };
        let rail_width = if small {
            90.
        } else if w < 1550. {
            158.
        } else {
            194.
        };
        let gap = if small { 6. } else { 14. };
        // Keep at least 820 px for the three columns of the shared Builds overview.
        let inner = w - 2. * (padding + rail_width + gap);
        let toolbar = self.toolbar(cx);
        let mut center = col().flex_1().min_h_0().child(toolbar);
        let body = if self.builds {
            let items = self.shell.read(cx).draft_setup_tab == DraftSetupTab::Items;
            if !items && let Some(id) = self.lobby.opponent() {
                center = center.child(self.presets(id, cx))
            }
            self.editor(inner, cx)
        } else {
            if !self.lobby.locked {
                center = center.child(self.controls(cx))
            }
            self.picks(cx)
        };
        let work = center
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(9.))
                    .bg(c(PATYNA_RAISED))
                    .child(
                        div()
                            .id("preview-body")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(col().w_full().child(body)),
                    )
                    .child(Scrollbar::vertical(&self.scroll)),
            )
            .child(self.footer(cx));
        col()
            .size_full()
            .px(px(padding))
            .pb(px(10.))
            .bg(c(PATYNA_COAL))
            .text_color(c(PATYNA_TEXT_PRIMARY))
            .font_family(FONT_SANS)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|p, _, _, cx| {
                    p.shell.update(cx, |s, cx| {
                        if s.champ_skill_popup_pinned {
                            s.champ_skill_popup_pinned = false;
                            s.champ_skill_popup_hovered = false;
                            cx.notify()
                        }
                    })
                }),
            )
            .child(self.demo(cx))
            .child(self.status(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(gap))
                    .child(
                        col()
                            .pt(px(56.))
                            .pb(px(62.))
                            .child(self.rail(false, rail_width, cx).h_full()),
                    )
                    .child(work)
                    .child(
                        col()
                            .pt(px(56.))
                            .pb(px(62.))
                            .child(self.rail(true, rail_width, cx).h_full()),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(number(
                        "SAMPLE DATA   /   No League connection",
                        10.,
                        PATYNA_TEXT_MUTED,
                    ))
                    .child(text(
                        "Odds and damage use locked picks only",
                        11.,
                        PATYNA_TEXT_SECONDARY,
                    )),
            )
    }
}
