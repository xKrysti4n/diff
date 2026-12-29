use std::time::Duration;

use diff_types::{AugmentRarity, Tier};
use egui_winit::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, RichText, Stroke, Vec2,
};

use crate::state::{AugmentBannerPlacement, OverlayState, WindowBounds};
use crate::widgets::dither::{DITHER_FRAMES, DitherTextureCache, tier_visual};
use crate::widgets::{OverlayWidget, theme};

/// Astra's Diegetic Bayer 4x4 Lobby / Champ Select HUD:
/// - Bench portraits: tier letter + win rate nestled cleanly inside the bottom 34% of each
///   bench portrait with matching B/A/S Bayer 4x4 dithering (never covers champion faces,
///   never protrudes outside the portrait border).
/// - Right panel (`<aside>`): translucent dark Hextech obsidian with selected champion header,
///   recommended Top 3 Augments, team damage profile bar, and borderless ally summary.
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

        // 1. Bench Portraits: pure animated Bayer 4x4 rarity dithering inside the bottom of each
        //    portrait (zero letters/text clutter; Mythic Red for the best bench pick).
        // LoL 16:9 client bench geometry (1920x1080 reference):
        // 10 square portraits starting at x=528, step=88, size=72, top y=16
        if !p.champ_select_bench.is_empty() {
            let slot_size = client_win.width * (72.0 / 1920.0);
            let step_x = client_win.width * (88.0 / 1920.0);
            let start_x = client_win.left + client_win.width * (528.0 / 1920.0);
            let top_y = client_win.top + client_win.height * (16.0 / 1080.0);

            let best_bench_idx = p
                .champ_select_bench
                .iter()
                .take(10)
                .enumerate()
                .max_by(|(_, a), (_, b)| a.win_rate.total_cmp(&b.win_rate))
                .and_then(|(i, b)| if b.win_rate >= 51.0 { Some(i) } else { None });

            for (idx, b) in p.champ_select_bench.iter().take(10).enumerate() {
                let visual_tier = if b.tier == Tier::SPlus || best_bench_idx == Some(idx) {
                    Tier::SPlus
                } else {
                    b.tier
                };
                let vis = tier_visual(visual_tier);
                let is_selected = state.selected_bench_idx == Some(idx);
                let slot_left = start_x + idx as f32 * step_x;
                let band_h = (slot_size * 0.44).clamp(18.0, 34.0);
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
                            Color32::from_rgba_unmultiplied(3, 10, 16, 145),
                        );

                        if show_dither {
                            let tex = self
                                .dither_cache
                                .bench_texture(ctx, visual_tier, anim_frame);
                            painter.image(
                                tex.id(),
                                band_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }

                        // Centered Win Rate % inside the bottom band (no tier letters)
                        let wr_size = (slot_size * 0.21).clamp(9.0, 12.0);
                        let shadow = Color32::from_rgba_unmultiplied(0, 8, 14, 245);
                        let ivory = Color32::from_rgb(242, 236, 220);
                        let stat_font = FontId::new(wr_size, FontFamily::Name("hex_stat".into()));
                        let wr_s = format!("{:.1}%", b.win_rate);
                        let g_w = painter.layout_no_wrap(wr_s.clone(), stat_font.clone(), ivory);
                        let g_ws = painter.layout_no_wrap(wr_s, stat_font, shadow);
                        let wp = Pos2::new(
                            band_rect.center().x - g_w.size().x * 0.5,
                            band_rect.center().y - g_w.size().y * 0.5,
                        );
                        painter.galley(wp + Vec2::new(0.0, 1.0), g_ws, shadow);
                        painter.galley(wp, g_w, ivory);

                        // Subtle highlight frame if selected or Mythic Red best swap
                        if is_selected {
                            painter.rect_stroke(
                                full_rect,
                                CornerRadius::same(2),
                                Stroke::new(1.5, Color32::from_rgb(242, 236, 220)),
                                egui::StrokeKind::Inside,
                            );
                        } else if visual_tier == Tier::SPlus {
                            painter.rect_stroke(
                                full_rect,
                                CornerRadius::same(2),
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

        // 2. Right Panel (<aside>): Selected Champion + Recommended Augments + Team Damage
        let rail_w = (client_win.width * 0.175).clamp(205.0, 248.0);
        let rail_x = (client_win.left + client_win.width - rail_w - 14.0).max(12.0);
        let rail_y = client_win.top + client_win.height * 0.165;

        let preview_champ = state
            .selected_bench_idx
            .and_then(|i| p.champ_select_bench.get(i))
            .or_else(|| p.champ_select_allies.iter().find(|a| a.is_local));

        egui::Area::new(egui::Id::unique("champ_select_comp_rail"))
            .fixed_pos([rail_x, rail_y])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(4, 14, 22, 224))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(200, 170, 110, 72),
                    ))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(11, 9))
                    .show(ui, |ui| {
                        ui.set_width(rail_w - 22.0);

                        // Selected / Local Champion Header
                        if let Some(champ) = preview_champ {
                            let vis = tier_visual(champ.tier);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&champ.name)
                                        .strong()
                                        .size(13.0)
                                        .color(Color32::from_rgb(242, 236, 220)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{:.1}%", champ.win_rate))
                                                .monospace()
                                                .size(11.0)
                                                .color(Color32::from_rgba_unmultiplied(
                                                    218, 210, 194, 215,
                                                )),
                                        );
                                        ui.label(
                                            RichText::new(vis.label)
                                                .strong()
                                                .size(13.0)
                                                .color(vis.tone),
                                        );
                                    },
                                );
                            });

                            if !champ.top_augments.is_empty() {
                                ui.add_space(5.0);
                                draw_brass_divider(ui, rail_w - 24.0);
                                ui.add_space(5.0);

                                ui.label(
                                    RichText::new("POLECANE ULEPSZENIA")
                                        .size(8.5)
                                        .color(Color32::from_rgba_unmultiplied(200, 170, 110, 185)),
                                );
                                ui.add_space(3.0);

                                for aug in &champ.top_augments {
                                    let rcol = match aug.rarity {
                                        AugmentRarity::Prismatic => theme::VIOLET,
                                        AugmentRarity::Gold => theme::GOLD,
                                        AugmentRarity::Silver => theme::TEXT_SECONDARY,
                                    };
                                    let aug_tier = if aug.win_rate >= 56.0 {
                                        tier_visual(diff_types::Tier::S)
                                    } else if aug.win_rate >= 52.5 {
                                        tier_visual(diff_types::Tier::A)
                                    } else {
                                        tier_visual(diff_types::Tier::B)
                                    };
                                    ui.horizontal(|ui| {
                                        let (dot_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(6.0, 6.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot_rect.center(), 2.5, rcol);
                                        ui.label(
                                            RichText::new(&aug.name)
                                                .size(10.5)
                                                .color(Color32::from_rgb(232, 224, 208)),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("{:.1}%", aug.win_rate))
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(Color32::from_rgba_unmultiplied(
                                                            210, 204, 192, 195,
                                                        )),
                                                );
                                                ui.label(
                                                    RichText::new(aug_tier.label)
                                                        .strong()
                                                        .size(10.0)
                                                        .color(aug_tier.tone),
                                                );
                                            },
                                        );
                                    });
                                }
                            }
                        }

                        // Team Damage Profile
                        if let Some([ad, ap, tr]) = p.team_damage_profile {
                            ui.add_space(6.0);
                            draw_brass_divider(ui, rail_w - 24.0);
                            ui.add_space(5.0);

                            ui.label(
                                RichText::new("OBRAZENIA DRUZYNY")
                                    .size(8.5)
                                    .color(Color32::from_rgba_unmultiplied(200, 170, 110, 185)),
                            );
                            ui.add_space(3.0);

                            let bar_w = rail_w - 24.0;
                            let (bar_rect, _) =
                                ui.allocate_exact_size(Vec2::new(bar_w, 4.0), egui::Sense::hover());
                            let total = (ad + ap + tr).max(1.0);
                            let ad_w = bar_w * (ad / total);
                            let ap_w = bar_w * (ap / total);
                            let tr_w = (bar_w - ad_w - ap_w).max(0.0);

                            ui.painter().rect_filled(
                                Rect::from_min_size(bar_rect.min, Vec2::new(ad_w, 4.0)),
                                CornerRadius::same(1),
                                Color32::from_rgb(230, 175, 92),
                            );
                            ui.painter().rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(bar_rect.min.x + ad_w, bar_rect.min.y),
                                    Vec2::new(ap_w, 4.0),
                                ),
                                CornerRadius::same(1),
                                Color32::from_rgb(100, 235, 210),
                            );
                            if tr_w > 1.0 {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(bar_rect.min.x + ad_w + ap_w, bar_rect.min.y),
                                        Vec2::new(tr_w, 4.0),
                                    ),
                                    CornerRadius::same(1),
                                    Color32::from_rgb(242, 236, 220),
                                );
                            }

                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{:.0}% AD", ad))
                                        .monospace()
                                        .size(8.5)
                                        .color(Color32::from_rgb(230, 175, 92)),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("{:.0}% AP", ap))
                                                .monospace()
                                                .size(8.5)
                                                .color(Color32::from_rgb(100, 235, 210)),
                                        );
                                    },
                                );
                            });

                            if let Some(warn) = p.comp_warnings.first() {
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(warn)
                                        .size(8.5)
                                        .color(Color32::from_rgb(255, 206, 114)),
                                );
                            }
                        }

                        // Compact Borderless Ally Roster
                        if !p.champ_select_allies.is_empty() {
                            ui.add_space(5.0);
                            draw_brass_divider(ui, rail_w - 24.0);
                            ui.add_space(4.0);

                            for ally in &p.champ_select_allies {
                                let vis = tier_visual(ally.tier);
                                egui::Frame::NONE
                                    .fill(if ally.is_local {
                                        Color32::from_rgba_unmultiplied(255, 206, 114, 18)
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .corner_radius(CornerRadius::same(3))
                                    .inner_margin(Margin::symmetric(4, 2))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&ally.name).size(10.0).color(
                                                if ally.is_local {
                                                    Color32::from_rgb(255, 206, 114)
                                                } else {
                                                    Color32::from_rgb(224, 216, 200)
                                                },
                                            ));
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{:.1}%",
                                                            ally.win_rate
                                                        ))
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(Color32::from_rgba_unmultiplied(
                                                            205, 198, 186, 195,
                                                        )),
                                                    );
                                                    ui.label(
                                                        RichText::new(vis.label)
                                                            .strong()
                                                            .size(10.0)
                                                            .color(vis.tone),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            }
                        }
                    });
            });
    }
}

fn draw_brass_divider(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        CornerRadius::ZERO,
        Color32::from_rgba_unmultiplied(200, 170, 110, 48),
    );
}
