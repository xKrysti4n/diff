use diff_types::{AugmentVerdict, OverlayAugmentEntry, Tier};
use egui_winit::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::state::OverlayState;
use crate::widgets::{theme, OverlayWidget};

/// Renders 3 crisp floating verdict banners aligned with the 3 ARAM Mayhem augment cards.
pub struct AugmentCardsWidget;

impl OverlayWidget for AugmentCardsWidget {
    fn id(&self) -> &'static str {
        "augment_cards_widget"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        let detected: Vec<&OverlayAugmentEntry> = state
            .payload
            .augments
            .iter()
            .filter(|a| a.detected_now)
            .take(3)
            .collect();

        if detected.is_empty() {
            return;
        }

        let best_wr = detected
            .iter()
            .map(|a| a.win_rate)
            .fold(f32::NEG_INFINITY, f32::max);

        let screen = ctx.content_rect();
        let card_w = (screen.width() * 0.21).clamp(220.0, 320.0);
        let y_pos = screen.height() * 0.44;
        let x_centers = [
            screen.width() * 0.255,
            screen.width() * 0.500,
            screen.width() * 0.745,
        ];

        for (idx, aug) in detected.iter().enumerate() {
            let is_best = (aug.win_rate - best_wr).abs() < 0.05
                && aug.verdict != Some(AugmentVerdict::Reroll);
            let effective_verdict = if is_best {
                AugmentVerdict::BestPick
            } else {
                aug.verdict.unwrap_or(AugmentVerdict::Pickable)
            };

            let (label, accent, bg) = match effective_verdict {
                AugmentVerdict::BestPick => (
                    "BEST PICK",
                    theme::EMERALD,
                    Color32::from_rgba_unmultiplied(15, 22, 19, 240),
                ),
                AugmentVerdict::Pickable => (
                    "PICKABLE",
                    theme::SKY,
                    Color32::from_rgba_unmultiplied(16, 18, 24, 240),
                ),
                AugmentVerdict::Reroll => (
                    "REROLL",
                    theme::ROSE,
                    Color32::from_rgba_unmultiplied(24, 15, 17, 240),
                ),
            };

            let tier_str = match aug.tier {
                Tier::SPlus => "S+",
                Tier::S => "S",
                Tier::A => "A",
                Tier::B => "B",
                Tier::C => "C",
                Tier::D => "D",
            };

            let sign = if aug.delta_pp >= 0.0 { "+" } else { "" };
            let rank_text = if aug.rarity_rank > 0 && aug.rarity_total > 0 {
                format!(
                    "{:?} #{}/{} · Tier {}",
                    aug.rarity, aug.rarity_rank, aug.rarity_total, tier_str
                )
            } else {
                format!("{:?} · Tier {}", aug.rarity, tier_str)
            };

            let x_left = x_centers[idx] - card_w * 0.5;
            egui::Area::new(egui::Id::unique(("augment_card_banner", idx)))
                .fixed_pos([x_left, y_pos])
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(bg)
                        .stroke(Stroke::new(1.25, accent))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_min_width(card_w - 28.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(label)
                                        .strong()
                                        .size(12.5)
                                        .color(accent),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{sign}{:.1}pp · WR {:.1}%",
                                        aug.delta_pp, aug.win_rate
                                    ))
                                    .monospace()
                                    .strong()
                                    .size(13.0)
                                    .color(theme::TEXT_PRIMARY),
                                );
                                ui.label(
                                    RichText::new(rank_text)
                                        .monospace()
                                        .size(10.5)
                                        .color(theme::TEXT_SECONDARY),
                                );
                                ui.label(
                                    RichText::new(&aug.name)
                                        .size(11.0)
                                        .color(theme::TEXT_MUTED),
                                );
                            });
                        });
                });
        }
    }
}
