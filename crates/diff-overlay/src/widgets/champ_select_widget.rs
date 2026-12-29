use std::time::Duration;

use diff_types::{AugmentRarity, Tier};
use egui_winit::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, Vec2,
};

use crate::state::{AugmentBannerPlacement, OverlayState, WindowBounds};
use crate::widgets::dither::{DITHER_FRAMES, DitherTextureCache, tier_visual};
use crate::widgets::{OverlayWidget, theme};

#[derive(Default)]
pub struct ChampSelectWidget {
    dither_cache: DitherTextureCache,
}

impl OverlayWidget for ChampSelectWidget {
    fn id(&self) -> &'static str {
        "champ_select_widget"
    }

    fn on_match_ended(&mut self) {
        self.dither_cache.clear();
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_champ_select_auto() {
            return;
        }

        let p = &state.payload;
        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point().max(0.5);
        // Convert Win32 physical pixel bounds into egui logical points (100%/125%/150% DPI safe)
        let client_win = state
            .league_client_bounds
            .map(|b| WindowBounds {
                left: b.left / ppp,
                top: b.top / ppp,
                width: b.width / ppp,
                height: b.height / ppp,
                foreground: b.foreground,
            })
            .unwrap_or(WindowBounds {
                left: screen.left() + (screen.width() - 1280.0).max(0.0) * 0.5,
                top: screen.top() + (screen.height() - 720.0).max(0.0) * 0.5,
                width: screen.width().min(1280.0),
                height: screen.height().min(720.0),
                foreground: true,
            });

        let show_dither = state.banner_placement == AugmentBannerPlacement::OnCard;
        let anim_frame = if show_dither && !p.champ_select_bench.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(110));
            ((ctx.input(|i| i.time) * 6.0) as usize) % DITHER_FRAMES
        } else {
            0
        };

        // LoL 16:9 client bench geometry (1920x1080 reference):
        // 10 square portraits starting at x=528, step=88, size=72, top y=16
        if !p.champ_select_bench.is_empty() {
            let slot_size = client_win.width * (72.0 / 1920.0);
            let step_x = client_win.width * (88.0 / 1920.0);
            let start_x = client_win.left + client_win.width * (528.0 / 1920.0);
            let top_y = client_win.top + client_win.height * (16.0 / 1080.0);

            for (idx, b) in p.champ_select_bench.iter().take(10).enumerate() {
                let visual_tier = b.tier;
                let vis = tier_visual(visual_tier);
                let is_selected = state.selected_bench_idx == Some(idx);
                let slot_left = start_x + idx as f32 * step_x;
                let band_h = slot_size * 0.36;
                let band_top = top_y + slot_size - band_h;

                egui::Area::new(egui::Id::unique(("bench_dither_slot", idx)))
                    .fixed_pos([slot_left, top_y])
                    .show(ctx, |ui| {
                        let (full_rect, resp) = ui.allocate_exact_size(
                            Vec2::new(slot_size, slot_size),
                            egui::Sense::click(),
                        );

                        let painter = ui.painter();
                        let band_rect = Rect::from_min_size(
                            Pos2::new(full_rect.left() + 1.0, band_top),
                            Vec2::new((slot_size - 2.0).max(8.0), band_h - 1.0),
                        );

                        // Subtle dark bottom scrim + animated Bayer 4x4 dither + Win Rate % (no letters)
                        painter.rect_filled(
                            band_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(9, 9, 11, 225),
                        );

                        if show_dither && b.rank != 0 {
                            let tex = self
                                .dither_cache
                                .bench_texture(ctx, visual_tier, anim_frame);
                            painter.image(
                                tex.id(),
                                band_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::from_white_alpha(50),
                            );
                        }

                        painter.text(
                            band_rect.center(),
                            Align2::CENTER_CENTER,
                            rate(b.win_rate, b.rank != 0),
                            FontId::proportional(slot_size * 0.225),
                            IVORY,
                        );
                        if is_selected {
                            painter.rect_stroke(
                                full_rect,
                                CornerRadius::ZERO,
                                Stroke::new(1.5, Color32::from_rgb(242, 236, 220)),
                                egui::StrokeKind::Inside,
                            );
                        } else if b.rank != 0 && visual_tier == Tier::SPlus {
                            painter.rect_stroke(
                                full_rect,
                                CornerRadius::ZERO,
                                Stroke::new(1.2, vis.tone),
                                egui::StrokeKind::Inside,
                            );
                        }

                        if resp.clicked() {
                            state.selected_bench_idx = Some(idx);
                        }
                    });
            }
        }

        let preview = state
            .selected_bench_idx
            .and_then(|i| p.champ_select_bench.get(i));
        let champion = preview.or_else(|| p.champ_select_allies.iter().find(|a| a.is_local));
        let allies = p
            .champ_select_allies
            .iter()
            .filter(|a| preview.is_some() || !a.is_local);
        let mut rail = Rail::new(ctx, client_win);
        if let Some(champ) = champion {
            rail.row(
                &champ.name,
                champ.win_rate,
                (champ.rank != 0).then_some(champ.tier),
                None,
                true,
            );
            if !champ.top_augments.is_empty() {
                rail.section("POLECANE ULEPSZENIA");
                for aug in champ.top_augments.iter().take(3) {
                    let rarity = match aug.rarity {
                        AugmentRarity::Prismatic => Color32::from_rgb(196, 181, 253),
                        AugmentRarity::Gold => theme::GOLD,
                        AugmentRarity::Silver => Color32::from_rgb(212, 212, 216),
                    };
                    let tier = if aug.win_rate >= 56.0 {
                        Tier::S
                    } else if aug.win_rate >= 52.5 {
                        Tier::A
                    } else {
                        Tier::B
                    };
                    rail.row(
                        &aug.name,
                        aug.win_rate,
                        (aug.win_rate > 0.0).then_some(tier),
                        Some(rarity),
                        false,
                    );
                }
            }
        }
        if let Some(parts) = p
            .team_damage_profile
            .filter(|v| v.iter().sum::<f32>() > 0.0)
        {
            rail.section("OBRAŻENIA DRUŻYNY");
            rail.damage(parts);
            if let Some(warning) = p.comp_warnings.first() {
                rail.label(warning, 0., 224., 11., theme::GOLD, false);
                rail.y += 21.;
            }
        }
        if allies.clone().next().is_some() {
            rail.section("DRUŻYNA");
            for ally in allies {
                rail.row(
                    &ally.name,
                    ally.win_rate,
                    (ally.rank != 0).then_some(ally.tier),
                    None,
                    false,
                );
            }
        }
        rail.finish();
    }
}

const IVORY: Color32 = Color32::from_rgb(240, 230, 210);
const BRASS: Color32 = Color32::from_rgb(200, 170, 110);

fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("serif".into()))
}

fn rate(wr: f32, known: bool) -> String {
    if known {
        format!("{wr:.1}%")
    } else {
        "—".into()
    }
}

// All measurements use a 1280 × 720 client. Scale once, including the text,
// so a change of Windows DPI cannot push the rail onto the selection cards.
struct Rail {
    painter: egui::Painter,
    background: egui::layers::ShapeIdx,
    origin: Pos2,
    scale: f32,
    y: f32,
}

impl Rail {
    fn new(ctx: &egui::Context, win: WindowBounds) -> Self {
        let scale = (win.width / 1280.).min(win.height / 720.);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::unique("champ_select_comp_rail"),
        ));
        let background = painter.add(egui::Shape::Noop);
        Self {
            painter,
            background,
            origin: Pos2::new(win.left + win.width - 252. * scale, win.top + 132. * scale),
            scale,
            y: 0.,
        }
    }
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, self.y + y) * self.scale
    }
    fn finish(self) {
        // A right-anchored scrim mirrors the client's player strip.
        let mut mesh = egui::Mesh::default();
        let top = self.origin.y - 12. * self.scale;
        let bottom = self.at(0., 12.).y;
        for (x, alpha) in [(-28., 0), (0., 200), (150., 230), (252., 246)] {
            let color = Color32::from_rgba_unmultiplied(1, 12, 19, alpha);
            for y in [top, bottom] {
                mesh.colored_vertex(Pos2::new(self.at(x, 0.).x, y), color);
            }
        }
        for i in [0, 2, 4] {
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 2, i + 3);
        }
        self.painter.set(self.background, egui::Shape::mesh(mesh));
        for y in [top, bottom] {
            let edge = |x| Pos2::new(self.at(x, 0.).x, y);
            let stroke = Stroke::new(self.scale, Color32::from_rgb(110, 84, 38));
            self.painter.line_segment([edge(-9.), edge(238.)], stroke);
            let r = 3. * self.scale;
            self.painter.add(egui::Shape::convex_polygon(
                vec![
                    edge(238.),
                    edge(241.) - Vec2::Y * r,
                    edge(244.),
                    edge(241.) + Vec2::Y * r,
                ],
                Color32::from_rgb(1, 12, 19),
                stroke,
            ));
        }
    }
    fn label(&self, text: &str, x: f32, width: f32, size: f32, color: Color32, bold: bool) {
        let face = if bold {
            serif(size * self.scale)
        } else {
            FontId::proportional(size * self.scale)
        };
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), face, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width * self.scale);
        let galley = self.painter.layout_job(job);
        self.painter.galley(
            self.at(x, 12.) - Vec2::new(0., galley.size().y / 2.),
            galley,
            color,
        );
    }
    fn section(&mut self, title: &str) {
        self.y += 9.;
        self.painter.line_segment(
            [self.at(0., 0.), self.at(224., 0.)],
            Stroke::new(
                self.scale,
                Color32::from_rgba_unmultiplied(200, 170, 110, 62),
            ),
        );
        self.y += 6.;
        self.label(title, 0., 224., 10.5, BRASS, true);
        self.y += 24.;
    }
    fn row(&mut self, name: &str, wr: f32, tier: Option<Tier>, dot: Option<Color32>, header: bool) {
        let x = if let Some(color) = dot {
            self.painter
                .circle_filled(self.at(3., 12.), 2.5 * self.scale, color);
            13.
        } else {
            0.
        };
        self.label(
            name,
            x,
            137. - x,
            if header { 17. } else { 12.5 },
            IVORY,
            header,
        );
        if let Some(tier) = tier {
            let vis = tier_visual(tier);
            let center = self.at(155., 12.);
            self.painter.text(
                center,
                Align2::CENTER_CENTER,
                vis.label,
                serif(12. * self.scale),
                BRASS,
            );
        }
        self.painter.text(
            self.at(224., 12.),
            Align2::RIGHT_CENTER,
            rate(wr, tier.is_some()),
            FontId::proportional(if header { 13. } else { 12. } * self.scale),
            IVORY,
        );
        self.y += 25.;
    }
    fn damage(&mut self, parts: [f32; 3]) {
        let total = parts.iter().sum::<f32>();
        let mut left = 0.;
        for ((value, color), (x, label)) in parts
            .into_iter()
            .zip([BRASS, Color32::from_rgb(64, 188, 196), IVORY])
            .zip([(0., "AD"), (79., "AP"), (151., "TRUE")])
        {
            let pct = value / total * 100.;
            let width = 224. * value / total;
            if width > 0. {
                self.painter.rect_filled(
                    Rect::from_min_size(self.at(left, 3.), Vec2::new(width, 5.) * self.scale),
                    0.,
                    color,
                );
            }
            left += width;
            self.painter.text(
                self.at(x, 22.),
                Align2::LEFT_CENTER,
                format!("{label} {pct:.0}%"),
                FontId::proportional(11. * self.scale),
                color,
            );
        }
        self.y += 32.;
    }
}

#[test]
fn unknown_rank_does_not_display_placeholder_rate() {
    assert_eq!(rate(50., false), "—");
    assert_eq!(rate(50., true), "50.0%");
}
