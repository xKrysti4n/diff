use diff_types::{AppPhase, Tier};
use egui_winit::egui::{self, Align2, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::state::OverlayState;
use crate::widgets::{theme, OverlayWidget};

pub struct ChampSelectWidget;

impl OverlayWidget for ChampSelectWidget {
    fn id(&self) -> &'static str {
        "champ_select_widget"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        let p = &state.payload;
        if p.snapshot.phase != AppPhase::ChampSelect || p.champ_select_allies.is_empty() {
            return;
        }

        if !p.champ_select_bench.is_empty() {
            egui::Window::new("ARAM Bench")
                .title_bar(false)
                .resizable(false)
                .anchor(Align2::CENTER_TOP, [0.0, 52.0])
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("BENCH")
                                .monospace()
                                .size(10.5)
                                .color(theme::TEXT_MUTED),
                        );
                        for b in &p.champ_select_bench {
                            let (tier_str, color) = tier_style(b.tier);
                            egui::Frame::NONE
                                .fill(Color32::from_rgb(20, 20, 24))
                                .stroke(Stroke::new(1.0, color.linear_multiply(0.55)))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(&b.name)
                                                .strong()
                                                .size(11.0)
                                                .color(theme::TEXT_PRIMARY),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{tier_str} {:.1}%",
                                                b.win_rate
                                            ))
                                            .monospace()
                                            .size(10.5)
                                            .color(color),
                                        );
                                    });
                                });
                        }
                    });
                });
        }

        egui::Window::new("Champ Select Ranks")
            .default_pos([310.0, 120.0])
            .default_width(248.0)
            .resizable(false)
            .show(ctx, |ui| {
                for ally in &p.champ_select_allies {
                    let (tier_str, color) = tier_style(ally.tier);
                    egui::Frame::NONE
                        .fill(if ally.is_local {
                            Color32::from_rgba_unmultiplied(242, 242, 243, 18)
                        } else {
                            Color32::from_rgba_unmultiplied(20, 20, 24, 220)
                        })
                        .stroke(Stroke::new(
                            1.0,
                            if ally.is_local {
                                Color32::from_rgba_unmultiplied(242, 242, 243, 75)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                            },
                        ))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&ally.name)
                                        .strong()
                                        .size(12.0)
                                        .color(theme::TEXT_PRIMARY),
                                );
                                if ally.is_local {
                                    ui.label(
                                        RichText::new("YOU")
                                            .monospace()
                                            .strong()
                                            .size(9.5)
                                            .color(theme::TEXT_PRIMARY),
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ally.rank > 0 {
                                            ui.label(
                                                RichText::new(format!(
                                                    "#{}/{}",
                                                    ally.rank, ally.total_champs
                                                ))
                                                .monospace()
                                                .size(10.5)
                                                .color(theme::TEXT_SECONDARY),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "{tier_str} {:.1}%",
                                                ally.win_rate
                                            ))
                                            .monospace()
                                            .strong()
                                            .size(11.5)
                                            .color(color),
                                        );
                                    },
                                );
                            });
                        });
                    ui.add_space(3.0);
                }
            });
    }
}

fn tier_style(tier: Tier) -> (&'static str, Color32) {
    match tier {
        Tier::SPlus => ("S+", theme::GOLD),
        Tier::S => ("S", theme::VIOLET),
        Tier::A => ("A", theme::SKY),
        Tier::B => ("B", theme::TEXT_SECONDARY),
        Tier::C => ("C", Color32::from_rgb(217, 145, 102)),
        Tier::D => ("D", theme::ROSE),
    }
}
