use std::time::Duration;

use diff_types::OverlayAugmentEntry;
use egui_winit::egui::{self, Color32, FontId, Pos2, Rect, Vec2};

use crate::state::{AugmentBannerPlacement, OverlayState, WindowBounds};
use crate::widgets::OverlayWidget;
use crate::widgets::dither::{
    CARD_INNER_BOTTOM, CARD_WIDTH, DITHER_FRAMES, DitherTextureCache, tier_visual,
};

/// Keep the score inside the chamfered footer, clear of descriptions and rerolls.
#[derive(Default)]
pub struct AugmentCardsWidget {
    dither_cache: DitherTextureCache,
}

impl OverlayWidget for AugmentCardsWidget {
    fn id(&self) -> &'static str {
        "augment_cards_widget"
    }

    fn on_match_ended(&mut self) {
        self.dither_cache.clear();
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_augment_cards() {
            return;
        }

        let slots: Vec<Option<&OverlayAugmentEntry>> = if state.has_live_detected_augments() {
            state
                .live_detected_slots
                .iter()
                .map(|opt_id| {
                    opt_id.and_then(|id| state.payload.augments.iter().find(|a| a.id == id))
                })
                .collect()
        } else {
            let detected: Vec<&OverlayAugmentEntry> = state
                .payload
                .augments
                .iter()
                .filter(|a| a.detected_now)
                .take(4)
                .collect();
            let count = if detected.len() > 3 { 4 } else { 3 };
            let mut found = vec![None; count];
            for (slot, aug) in found.iter_mut().zip(detected) {
                *slot = Some(aug);
            }
            found
        };

        if slots.is_empty() || slots.iter().all(|s| s.is_none()) {
            return;
        }

        let screen = ctx.content_rect();
        let ppp = ctx.pixels_per_point().max(0.5);
        // Convert Win32 physical pixel bounds into egui logical points (100%/125%/150% DPI safe)
        let win = state
            .league_game_bounds
            .map(|b| WindowBounds {
                left: b.left / ppp,
                top: b.top / ppp,
                width: b.width / ppp,
                height: b.height / ppp,
                foreground: b.foreground,
            })
            .unwrap_or(WindowBounds {
                left: screen.left(),
                top: screen.top(),
                width: screen.width(),
                height: screen.height(),
                foreground: true,
            });

        let rects = crate::vision::augment_card_rects(win, slots.len());
        let middle = (rects[0].left + rects[rects.len() - 1].left) * 0.5;
        let best = best_slot(slots.iter().map(|slot| slot.map(display_score)));
        let show_dither = state.banner_placement == AugmentBannerPlacement::OnCard;
        let anim_frame = if show_dither {
            ctx.request_repaint_after(Duration::from_millis(85));
            ((ctx.input(|i| i.time) * 11.76) as usize) % DITHER_FRAMES
        } else {
            0
        };

        let unit = win.height / 1080.0;
        let inner_w = CARD_WIDTH * unit;
        let inner_bottom = win.top + CARD_INNER_BOTTOM * unit;
        let text_y = inner_bottom - 18.0 * unit;

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("augment_diegetic_dither_layer"),
        ));

        for (idx, slot) in slots.iter().take(rects.len()).enumerate() {
            let Some(aug) = slot else {
                continue;
            };
            // The OCR crop is offset slightly to the right of the ornamental axis.
            let cx = win.left + win.width * 0.5 + rects[idx].left - middle;
            let visual_tier = if best == Some(idx) {
                diff_types::Tier::SPlus
            } else {
                aug.tier
            };
            let vis = tier_visual(visual_tier);

            // 1. Animated Ordered Bayer 4x4 chamfered dither glow inside the bottom of the card
            if show_dither {
                let tex = self.dither_cache.card_texture(ctx, visual_tier, anim_frame);
                let dither_h = inner_w * vis.card_height_ratio;
                let dither_rect = Rect::from_min_size(
                    Pos2::new(cx - inner_w * 0.5, inner_bottom - dither_h),
                    Vec2::new(inner_w, dither_h),
                );
                painter.image(
                    tex.id(),
                    dither_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }

            let score = display_score(aug);
            let prefix = if aug.low_sample { "~" } else { "" };
            let sc_txt = format!("{prefix}{score:.1}");
            let sc_font_size = (17.5 * unit).clamp(11.0 / ppp, 24.0 / ppp);
            let tier_font_size = (10.5 * unit).clamp(8.0 / ppp, 16.0 / ppp);
            let iv_color = Color32::from_rgb(245, 239, 226);
            let tier_color = Color32::from_rgb(
                vis.tone.r().saturating_add(50),
                vis.tone.g().saturating_add(50),
                vis.tone.b().saturating_add(50),
            );
            let outline_col = Color32::from_rgba_unmultiplied(2, 9, 14, 245);
            let stat_font = FontId::proportional(sc_font_size);
            let tier_font = FontId::proportional(tier_font_size);

            let g_sc = painter.layout_no_wrap(sc_txt.clone(), stat_font.clone(), iv_color);
            let g_tier = painter.layout_no_wrap(vis.label.into(), tier_font.clone(), tier_color);
            let gap = 4.0 * unit;
            let total_w = g_sc.size().x + gap + g_tier.size().x;
            let start_x = cx - total_w * 0.5;
            let sc_pos = Pos2::new(start_x, text_y - g_sc.size().y * 0.5);
            let tier_pos = Pos2::new(
                start_x + g_sc.size().x + gap,
                text_y + g_sc.size().y * 0.5 - g_tier.size().y - 2.0 * unit,
            );

            let g_sc_out = painter.layout_no_wrap(sc_txt, stat_font, outline_col);
            let g_tier_out = painter.layout_no_wrap(vis.label.into(), tier_font, outline_col);
            let stroke_px = (1.15 * unit).max(1.0 / ppp);
            for (ox, oy) in [
                (-1.0, 0.0),
                (1.0, 0.0),
                (0.0, -1.0),
                (0.0, 1.0),
                (-1.0, -1.0),
                (1.0, -1.0),
                (-1.0, 1.0),
                (1.0, 1.0),
            ] {
                let delta = Vec2::new(ox * stroke_px, oy * stroke_px);
                painter.galley(sc_pos + delta, g_sc_out.clone(), outline_col);
                painter.galley(tier_pos + delta, g_tier_out.clone(), outline_col);
            }
            painter.galley(sc_pos, g_sc, iv_color);
            painter.galley(tier_pos, g_tier, tier_color);
        }
    }
}

fn display_score(aug: &OverlayAugmentEntry) -> f32 {
    if aug.score > 0.0 {
        aug.score
    } else {
        (50.0 + aug.delta_pp * 5.0).clamp(10.0, 99.0)
    }
}

fn best_slot(scores: impl Iterator<Item = Option<f32>>) -> Option<usize> {
    let mut ranked = scores
        .enumerate()
        .filter_map(|(i, s)| Some((i, (s? * 10.0).round())));
    let (mut index, mut high) = ranked.next()?;
    let mut unique = true;
    let mut comparable = false;
    for (i, score) in ranked {
        comparable = true;
        if score > high {
            (index, high, unique) = (i, score, true);
        } else if score == high {
            unique = false;
        }
    }
    (comparable && unique && high >= 600.0).then_some(index)
}

#[test]
fn recommendation_preserves_slots_and_avoids_visible_ties() {
    let best = |scores: [Option<f32>; 3]| best_slot(scores.into_iter());
    assert_eq!(best([None, Some(41.3), Some(84.9)]), Some(2));
    assert_eq!(best([Some(85.0), None, None]), None);
    assert_eq!(best([Some(85.0), Some(85.01), None]), None);
    assert_eq!(best([Some(59.9), Some(41.3), None]), None);
}
