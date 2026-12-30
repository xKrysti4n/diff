use super::{layout::*, *};
use gpui::Div;
use gpui_component::input::Input;

fn impact(delta: f32) -> Div {
    let tint = if delta >= 0. { PATYNA_ACCENT } else { RED };
    let width = (delta.abs() / 5.).min(1.);
    row()
        .w(relative(0.25))
        .min_w(px(192.))
        .gap(px(12.))
        .child(
            div()
                .h(px(6.))
                .w(relative(0.59))
                .rounded(px(3.))
                .bg(white_a(0.07))
                .child(
                    div()
                        .h_full()
                        .w(relative(width))
                        .rounded(px(3.))
                        .bg(c_alpha(tint, 0.80)),
                ),
        )
        .child(number(format!("{delta:+.1} pp"), 12., tint))
}
impl Preview {
    pub(super) fn controls(&self, cx: &mut Context<Self>) -> Div {
        let bans = self.lobby.stage == Stage::Bans;
        let known = self.lobby.opponent().is_some();
        let estimates = self.lobby.current().is_some();
        let input = self.shell.read(cx).draft_search_input.clone();
        let mut controls = row()
            .h(px(58.))
            .px(px(15.))
            .child(div().w(px(186.)).child(Input::new(&input)));
        if !bans {
            for (i, key) in ["Best fit", "Meta", "Counters"].into_iter().enumerate() {
                if i == 0 && !estimates || i == 2 && !known {
                    continue;
                }
                controls = controls.child(button(
                    key,
                    key,
                    self.sort == i || !estimates && i == 1,
                    cx,
                    move |p, _| p.sort = i,
                ));
            }
            controls = controls.child(div().flex_1()).child(button(
                "pool",
                "★ My pool",
                self.pool,
                cx,
                |p, _| p.pool = !p.pool,
            ));
        }

        let heads = if bans {
            ["Games", "Win rate", "Ban rate"]
        } else if !estimates {
            ["Games", "Pick rate", "Win rate"]
        } else {
            ["Mid WR", "VS WR", "Team if picked"]
        };
        let head = row()
            .px(px(18.))
            .h(px(34.))
            .bg(c(PATYNA_SURFACE))
            .child(number("CHAMPION", 11., PATYNA_TEXT_SECONDARY).flex_1())
            .when(estimates, |el| {
                el.child(
                    number("DRAFT IMPACT", 11., PATYNA_TEXT_SECONDARY)
                        .w(relative(0.25))
                        .min_w(px(192.)),
                )
            })
            .children(heads.map(|h| {
                number(h.to_uppercase(), 11., PATYNA_TEXT_SECONDARY)
                    .w(relative(if estimates { 0.132 } else { 0.18 }))
                    .min_w(px(105.))
                    .text_right()
            }));

        col()
            .flex_shrink_0()
            .rounded_t(px(9.))
            .bg(c(PATYNA_RAISED))
            .child(controls)
            .child(head)
    }
    pub(super) fn picks(&self, cx: &mut Context<Self>) -> AnyElement {
        let l = self.lobby;
        if l.locked {
            return self.recap(cx);
        }
        let bans = l.stage == Stage::Bans;
        let known = l.opponent().is_some();
        let estimates = l.current().is_some();
        let s = self.shell.read(cx);
        let query = s.draft_search.trim().to_lowercase();

        let mut results = (0..PICKS.len())
            .filter(|&i| {
                (bans || i != l.banned)
                    && (!self.pool || PICKS[i].pool)
                    && self.name(PICKS[i].id, cx).to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();
        let by = |i: usize| {
            let p = PICKS[i];
            if bans {
                p.ban
            } else if self.sort == 1 || !estimates {
                p.wr
            } else if self.sort == 2 && known {
                p.vs[l.rival]
            } else {
                l.preview(i).unwrap_or(p.wr)
            }
        };
        results.sort_by(|&a, &b| by(b).total_cmp(&by(a)));
        let mut body = col();
        if results.is_empty() {
            body = body.child(row().p(px(20.)).child(text(
                "No results. Clear the search or change the pool filter.",
                13.,
                PATYNA_TEXT_SECONDARY,
            )))
        }
        for (index, i) in results.into_iter().enumerate() {
            let p = PICKS[i];
            let active = i == if bans { l.banned } else { l.selected };
            let values = if bans {
                [
                    crate::data::fmt_int(p.games),
                    format!("{:.1}%", p.wr),
                    format!("{:.1}%", p.ban),
                ]
            } else if !estimates {
                [
                    crate::data::fmt_int(p.games),
                    format!("{:.1}%", p.games as f32 / 7000.),
                    format!("{:.1}%", p.wr),
                ]
            } else {
                [
                    format!("{:.1}%", p.wr),
                    if known {
                        format!("{:.1}%", p.vs[l.rival])
                    } else {
                        "—".into()
                    },
                    format!("{:.1}%", l.preview(i).unwrap_or_default()),
                ]
            };
            body = body.child(
                row()
                    .id(("candidate", i))
                    .px(px(16.))
                    .h(px(58.))
                    .cursor_pointer()
                    .relative()
                    .when(active, |r| {
                        r.child(
                            div()
                                .absolute()
                                .left_0()
                                .w(px(3.))
                                .h_full()
                                .bg(c(PATYNA_ACCENT)),
                        )
                    })
                    .border_b_1()
                    .border_color(if active {
                        c_alpha(PATYNA_ACCENT, 0.24)
                    } else {
                        white_a(0.045)
                    })
                    .when(active, |r| r.bg(wash(90., PATYNA_ACCENT, 0.15)))
                    .hover(|s| s.bg(c(PATYNA_HOVER)))
                    .on_click(cx.listener(move |v, _, _, cx| v.pick(i, cx)))
                    .child(
                        number(
                            format!("{:02}", index + 1),
                            12.,
                            if index == 0 {
                                PATYNA_TIER_S_PLUS
                            } else {
                                PATYNA_TEXT_MUTED
                            },
                        )
                        .w(px(22.)),
                    )
                    .child(self.icon(p.id, 38., cx))
                    .child(text(self.name(p.id, cx), 14., PATYNA_TEXT_PRIMARY))
                    .when(p.pool, |r| r.child(text("★", 13., PATYNA_GOLD_TEXT)))
                    .when(index == 0 && query.is_empty(), |el| {
                        el.child(
                            row()
                                .ml(px(5.))
                                .gap(px(4.))
                                .child(symbol("diff/icon-sparkles.svg", 14., PATYNA_TIER_S_PLUS))
                                .child(text(
                                    if bans {
                                        "Top ban"
                                    } else if known && self.sort == 2 {
                                        "Top counter"
                                    } else if self.sort == 1 || !estimates {
                                        "Highest WR"
                                    } else {
                                        "Best fit"
                                    },
                                    11.,
                                    PATYNA_TIER_S_PLUS,
                                )),
                        )
                    })
                    .child(div().flex_1())
                    .when_some(l.current().zip(l.preview(i)), |r, (before, after)| {
                        r.child(impact(after - before))
                    })
                    .children(values.into_iter().enumerate().map(|(j, v)| {
                        number(
                            v,
                            13.,
                            if j == 2 && (active || index == 0) {
                                PATYNA_ACCENT
                            } else {
                                PATYNA_TEXT_NUM
                            },
                        )
                        .w(relative(if estimates { 0.132 } else { 0.18 }))
                        .min_w(px(105.))
                        .text_right()
                    })),
            );
        }
        body.into_any_element()
    }
    fn recap_champion(&self, id: u32, right: bool, cx: &Context<Self>) -> Div {
        let line = col()
            .flex_1()
            .gap(px(4.))
            .when(right, |d| d.items_end())
            .child(text(self.name(id, cx), 14., PATYNA_TEXT_PRIMARY));
        if id == 0 {
            return line;
        }
        let profile = diff_core::compute_damage_profile(&[ChampionId(id)], &self.catalog);
        line.child(
            row()
                .child(number(format!("{:.0}% AD", profile.physical_pct), 11., RED))
                .child(number(
                    format!("{:.0}% AP", profile.magic_pct),
                    11.,
                    0xadb5ff,
                ))
                .child(number(
                    format!("{:.0}% True", profile.true_pct),
                    11.,
                    PATYNA_TEXT_SECONDARY,
                )),
        )
    }
    fn recap(&self, cx: &Context<Self>) -> AnyElement {
        let l = self.lobby;
        let [a, b] = l.teams();
        let mut body = col()
            .p(px(18.))
            .gap(px(8.))
            .child(title(if l.stage == Stage::Game {
                "Draft at game start"
            } else {
                "Lane matchups"
            }));
        for (i, role) in ["Top", "Jungle", "Mid", "Bot", "Support"]
            .into_iter()
            .enumerate()
        {
            let line = row()
                .h(px(64.))
                .px(px(16.))
                .rounded(px(7.))
                .bg(c(if i == 2 {
                    PATYNA_SELECTED_ROW
                } else {
                    PATYNA_SURFACE
                }))
                .child(self.icon(a[i], 36., cx))
                .child(self.recap_champion(a[i], false, cx))
                .child(
                    col()
                        .items_center()
                        .child(text(role, 13., PATYNA_TEXT_SECONDARY))
                        .when(i == 2 && l.opponent().is_some(), |r| {
                            r.child(number(
                                format!("{:.1}% lane WR", PICKS[l.selected].vs[l.rival]),
                                12.,
                                PATYNA_ACCENT,
                            ))
                        }),
                )
                .child(self.recap_champion(b[i], true, cx))
                .child(self.icon(b[i], 36., cx));
            body = body.child(line);
        }
        body.into_any_element()
    }
}
