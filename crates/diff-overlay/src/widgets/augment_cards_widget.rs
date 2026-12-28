use std::time::Duration;

use diff_types::{OverlayAugmentEntry, Tier};
use egui_winit::egui::{self, Color32, Pos2, Rect, Vec2};

use crate::state::{AugmentBannerPlacement, OverlayState, WindowBounds};
use crate::vision::augment_card_rects;
use crate::widgets::dither::{tier_visual, DitherTextureCache, DITHER_FRAMES};
use crate::widgets::OverlayWidget;

/// Pure Diegetic Bayer 4x4 Augment Card Overlay (zero letters, zero text clutter):
/// - Renders strictly INSIDE each card's inner dark bottom frame, flush with the chamfered
///   gold bottom border (pixel-calibrated against 1920x1080 LoL captures:
///   inner width = 0.2354 * H, inner bottom Y = 0.6478 * H, spacing = 0.341 * H).
/// - Uses the 6-tier RPG rarity palette (Common Grey -> Uncommon Green -> Rare Blue ->
///   Epic Purple -> Legendary Orange -> Mythic Red for the best pick).
/// - Press `Ctrl + Shift + P` to toggle the Bayer dithering effect on/off.
#[derive(Default)]
pub struct AugmentCardsWidget {
    dither_cache: DitherTextureCache,
}

impl OverlayWidget for AugmentCardsWidget {
    fn id(&self) -> &'static str {
        "augment_cards_widget"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_augment_cards() {
            return;
        }

        let slots: [Option<&OverlayAugmentEntry>; 3] = if state.has_live_detected_augments() {
            state.live_detected_slots.map(|opt_id| {
                opt_id.and_then(|id| state.payload.augments.iter().find(|a| a.id == id))
            })
        } else {
            let mut found = [None, None, None];
            for (slot, aug) in found
                .iter_mut()
                .zip(state.payload.augments.iter().filter(|a| a.detected_now).take(3))
            {
                *slot = Some(aug);
            }
            found
        };

        if slots.iter().all(|s| s.is_none()) {
            return;
        }

        let show_dither = state.banner_placement == AugmentBannerPlacement::OnCard;
        if !show_dither {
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

        let card_rects = augment_card_rects(win);
        ctx.request_repaint_after(Duration::from_millis(95));
        let anim_frame = ((ctx.input(|i| i.time) * 10.5) as usize) % DITHER_FRAMES;

        // Promote the single highest-WR card among the 3 (if decent, >= 51.0% WR) to Mythic Red
        // so the best pick on screen always stands out unmistakably.
        let detected_count = slots.iter().filter(|s| s.is_some()).count();
        let best_slot_idx = if detected_count >= 2 {
            slots
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|a| (i, a.win_rate)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .and_then(|(i, wr)| if wr >= 51.0 { Some(i) } else { None })
        } else {
            None
        };

        // Exact pixel-calibrated inner card geometry (254px / 1079px width, 699px / 1079px bottom)
        let inner_w = win.height * 0.2354;
        let inner_bottom = win.top + win.height * 0.6478;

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
    }
}
