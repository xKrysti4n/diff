use egui_winit::egui::{self, RichText};

use crate::state::OverlayState;
use crate::widgets::{OverlayWidget, theme};

pub struct BuildWidget;

impl OverlayWidget for BuildWidget {
    fn id(&self) -> &'static str {
        "build_widget"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_full_hud() {
            return;
        }
        let p = &state.payload;
        egui::Window::new("Build & Skill Order")
            .default_pos([16.0, 64.0])
            .default_width(276.0)
            .resizable(false)
            .collapsible(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let champ = p.champion_name.as_deref().unwrap_or("No Champion Active");
                    ui.label(
                        RichText::new(champ)
                            .strong()
                            .size(14.0)
                            .color(theme::TEXT_PRIMARY),
                    );
                    if let Some(wr) = p.champion_win_rate {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{wr:.1}% WR"))
                                    .monospace()
                                    .strong()
                                    .size(11.5)
                                    .color(theme::EMERALD),
                            );
                        });
                    }
                });

                if let Some(ref lg) = p.snapshot.live_game {
                    let mins = (lg.game_time_secs / 60.0).floor() as u32;
                    let secs = (lg.game_time_secs % 60.0).floor() as u32;
                    ui.label(
                        RichText::new(format!(
                            "In-Game · {:?} · {:02}:{:02} · Lv {}",
                            lg.mode, mins, secs, lg.level
                        ))
                        .monospace()
                        .size(11.0)
                        .color(theme::SKY),
                    );
                } else {
                    ui.label(
                        RichText::new(format!(
                            "Phase: {:?} · Patch {}",
                            p.snapshot.phase, p.snapshot.patch
                        ))
                        .monospace()
                        .size(11.0)
                        .color(theme::TEXT_SECONDARY),
                    );
                }

                let active_aug = state
                    .picked_augments
                    .last()
                    .map(|a| a.name.as_str())
                    .or(p.adaptive_build_augment.as_deref());
                if let Some(aug_name) = active_aug {
                    ui.add_space(4.0);
                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgba_unmultiplied(167, 139, 250, 28))
                        .stroke(egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgba_unmultiplied(167, 139, 250, 90),
                        ))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("Build: {aug_name}"))
                                    .size(10.0)
                                    .color(theme::VIOLET),
                            );
                        });
                }

                ui.add_space(6.0);
                ui.separator();

                if !p.skill_order.is_empty() {
                    let current_lvl = p
                        .snapshot
                        .live_game
                        .as_ref()
                        .map(|g| g.level as usize)
                        .unwrap_or(1);
                    let next_skill = p
                        .skill_order
                        .get(current_lvl.saturating_sub(1))
                        .map(|s| format!("{s:?}"))
                        .unwrap_or_else(|| "—".into());

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("NEXT SKILL")
                                .monospace()
                                .size(10.0)
                                .color(theme::TEXT_MUTED),
                        );
                        ui.label(
                            RichText::new(next_skill)
                                .monospace()
                                .strong()
                                .size(13.5)
                                .color(theme::TEXT_PRIMARY),
                        );
                        let order_preview: String = p
                            .skill_order
                            .iter()
                            .take(6)
                            .map(|s| format!("{s:?}"))
                            .collect::<Vec<_>>()
                            .join("→");
                        ui.label(
                            RichText::new(order_preview)
                                .monospace()
                                .size(10.5)
                                .color(theme::TEXT_SECONDARY),
                        );
                    });
                    ui.add_space(4.0);
                }

                ui.label(
                    RichText::new("ITEM PATH")
                        .monospace()
                        .size(10.0)
                        .color(theme::TEXT_MUTED),
                );
                if p.next_items.is_empty() {
                    ui.label(
                        RichText::new("Enter Champ Select or In-Game to load items.")
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                } else {
                    for item in &p.next_items {
                        ui.horizontal(|ui| {
                            let mark = if item.owned { "✓" } else { "•" };
                            let color = if item.owned {
                                theme::TEXT_MUTED
                            } else {
                                theme::TEXT_PRIMARY
                            };
                            ui.label(RichText::new(mark).monospace().color(if item.owned {
                                theme::EMERALD
                            } else {
                                theme::TEXT_SECONDARY
                            }));
                            ui.label(RichText::new(&item.name).size(12.0).color(color));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!("{}g", item.gold))
                                            .monospace()
                                            .size(10.5)
                                            .color(theme::GOLD),
                                    );
                                },
                            );
                        });
                    }
                }
            });
    }
}
