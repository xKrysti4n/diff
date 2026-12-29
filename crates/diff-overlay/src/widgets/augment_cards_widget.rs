use std::time::Duration;

use diff_types::{OverlayAugmentEntry, Tier};
use egui_winit::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Stroke, Vec2};

use crate::state::{AugmentBannerPlacement, OverlayState, WindowBounds};
use crate::vision::augment_card_rects;
use crate::widgets::OverlayWidget;
use crate::widgets::dither::{DITHER_FRAMES, DitherTextureCache, tier_visual};

/// Pure Diegetic Bayer 4x4 Augment Card Overlay (no tier letters — color rarity + win rate %):
/// - Renders strictly INSIDE each card's inner dark bottom frame, flush with the chamfered
///   gold bottom border (pixel-calibrated against 1920x1080 LoL captures:
///   inner width = 0.2354 * H, inner bottom Y = 0.6478 * H, spacing = 0.341 * H).
/// - Uses the 6-tier RPG rarity palette (Common Grey -> Uncommon Green -> Rare Blue ->
///   Epic Purple -> Legendary Orange -> Mythic Red for the best pick).
/// - Displays the crisp win rate percentage in Segoe UI Semibold flanked by subtle hairlines.
/// - Press `Ctrl + Shift + P` to toggle the Bayer dithering effect on/off.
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

        let card_rects = augment_card_rects(win, slots.len());
        let show_dither = state.banner_placement == AugmentBannerPlacement::OnCard;
        let anim_frame = if show_dither {
            ctx.request_repaint_after(Duration::from_millis(95));
            ((ctx.input(|i| i.time) * 10.5) as usize) % DITHER_FRAMES
        } else {
            0
        };

        // Promote the single highest blended-score card among the 3 (if above average, >= 60.0)
        // to Mythic Red so the true best pick on screen always stands out unmistakably.
        let detected_count = slots.iter().filter(|s| s.is_some()).count();
        let best_slot_idx = if detected_count >= 2 {
            slots
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|a| (i, a.score)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .and_then(|(i, sc)| if sc >= 60.0 { Some(i) } else { None })
        } else {
            None
        };

        // Exact pixel-calibrated inner card geometry (254px / 1079px width, 699px / 1079px bottom)
        let inner_w = win.height * 0.2354;
        let inner_bottom = win.top + win.height * 0.6478;
        let text_y = inner_bottom - inner_w * 0.092;

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("augment_diegetic_dither_layer"),
        ));

        for (idx, slot) in slots.iter().enumerate() {
            let Some(aug) = slot else {
                continue;
            };
            let rect = card_rects[idx];
            let cx = rect.left + rect.width * 0.5;

            let visual_tier = if aug.tier == Tier::SPlus || best_slot_idx == Some(idx) {
                Tier::SPlus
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

            // 2. Centered MetaSRC-style blended score (0..100, no tier letters) + fading 1px hairlines
            let sc_font_size = (inner_w * 0.084).clamp(12.0, 18.0);
            let display_score = if aug.score > 0.0 {
                aug.score
            } else {
                (50.0 + aug.delta_pp * 5.0).clamp(10.0, 99.0)
            };
            let sc_txt = if aug.low_sample {
                format!("~{display_score:.1}")
            } else {
                format!("{display_score:.1}")
            };

            let iv_color = Color32::from_rgb(242, 236, 220); // #f2ecdc
            let shadow_col = Color32::from_rgba_unmultiplied(0, 8, 14, 245);
            let stat_font = FontId::new(sc_font_size, FontFamily::Name("hex_stat".into()));

            let g_sc = painter.layout_no_wrap(sc_txt.clone(), stat_font.clone(), iv_color);
            let g_sc_shadow = painter.layout_no_wrap(sc_txt, stat_font, shadow_col);

            let sc_w = g_sc.size().x;
            let sc_h = g_sc.size().y;
            let gap = (inner_w * 0.042).clamp(6.0, 11.0);
            let line_len = (inner_w * 0.16).clamp(18.0, 38.0);
            let content_left = cx - sc_w * 0.5;
            let content_right = cx + sc_w * 0.5;

            draw_faded_hairline(
                &painter,
                content_left - gap - line_len,
                content_left - gap,
                text_y,
                vis.tone,
                true,
            );
            draw_faded_hairline(
                &painter,
                content_right + gap,
                content_right + gap + line_len,
                text_y,
                vis.tone,
                false,
            );

            let sc_pos = Pos2::new(content_left, text_y - sc_h * 0.50);
            painter.galley(sc_pos + Vec2::new(0.0, 1.5), g_sc_shadow, shadow_col);
            painter.galley(sc_pos, g_sc, iv_color);
        }
    }
}

/// Draws a 1px horizontal hairline that fades smoothly across 6 segments.
fn draw_faded_hairline(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    y: f32,
    tone: Color32,
    fade_in_right: bool,
) {
    const STEPS: usize = 6;
    let dx = (x1 - x0) / STEPS as f32;
    for s in 0..STEPS {
        let t = (s as f32 + 0.5) / STEPS as f32;
        let strength = if fade_in_right { t } else { 1.0 - t };
        let alpha = (strength * strength * 155.0) as u8;
        let col = Color32::from_rgba_unmultiplied(tone.r(), tone.g(), tone.b(), alpha);
        let sx0 = x0 + dx * s as f32;
        let sx1 = sx0 + dx;
        painter.line_segment(
            [Pos2::new(sx0, y), Pos2::new(sx1, y)],
            Stroke::new(1.0, col),
        );
    }
}
