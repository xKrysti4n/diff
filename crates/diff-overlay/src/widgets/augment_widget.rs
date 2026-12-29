use diff_types::AugmentRarity;
use egui_winit::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

use crate::state::OverlayState;
use crate::widgets::{OverlayWidget, theme};

pub struct AugmentWidget;

impl OverlayWidget for AugmentWidget {
    fn id(&self) -> &'static str {
        "augment_widget"
    }

    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState) {
        if !state.show_full_hud() {
            return;
        }
        egui::Window::new("ARAM Mayhem Augments")
            .default_pos([16.0, 345.0])
            .default_width(316.0)
            .resizable(false)
            .collapsible(true)
            .show(ctx, |ui| {
                let search_id = ui.make_persistent_id("overlay_augment_search");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.augment_query)
                        .id(search_id)
                        .hint_text("Search augment (Ctrl+Shift+A)...")
                        .desired_width(f32::INFINITY),
                );
                if state.focus_augment_search {
                    resp.request_focus();
                    state.focus_augment_search = false;
                }

                ui.add_space(6.0);

                let needle = state.augment_query.trim().to_lowercase();
                let mut rows: Vec<_> = state
                    .payload
                    .augments
                    .iter()
                    .filter(|a| {
                        needle.is_empty()
                            || a.name.to_lowercase().contains(&needle)
                            || a.synergy_note
                                .as_deref()
                                .unwrap_or("")
                                .to_lowercase()
                                .contains(&needle)
                    })
                    .collect();

                rows.sort_by_key(|a| !a.detected_now);

                if rows.is_empty() {
                    ui.label(
                        RichText::new("No matching augments.")
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(224.0)
                        .show(ui, |ui| {
                            for aug in rows.into_iter().take(8) {
                                let rarity_color = match aug.rarity {
                                    AugmentRarity::Prismatic => theme::VIOLET,
                                    AugmentRarity::Gold => theme::GOLD,
                                    AugmentRarity::Silver => theme::TEXT_SECONDARY,
                                };

                                let (frame_bg, frame_stroke) = if aug.detected_now {
                                    (
                                        Color32::from_rgba_unmultiplied(242, 242, 243, 18),
                                        Stroke::new(1.0, theme::TEXT_PRIMARY),
                                    )
                                } else {
                                    (
                                        Color32::from_rgba_unmultiplied(20, 20, 24, 220),
                                        Stroke::new(
                                            1.0,
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 16),
                                        ),
                                    )
                                };

                                egui::Frame::NONE
                                    .fill(frame_bg)
                                    .stroke(frame_stroke)
                                    .corner_radius(CornerRadius::same(7))
                                    .inner_margin(Margin::same(7))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            if aug.detected_now {
                                                ui.label(
                                                    RichText::new("LIVE")
                                                        .monospace()
                                                        .size(9.5)
                                                        .strong()
                                                        .color(theme::EMERALD),
                                                );
                                            }
                                            ui.label(
                                                RichText::new(&aug.name)
                                                    .strong()
                                                    .size(12.0)
                                                    .color(theme::TEXT_PRIMARY),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    let tier_str = match aug.tier {
                                                        diff_types::Tier::SPlus => "S+",
                                                        diff_types::Tier::S => "S",
                                                        diff_types::Tier::A => "A",
                                                        diff_types::Tier::B => "B",
                                                        diff_types::Tier::C => "C",
                                                        diff_types::Tier::D => "D",
                                                    };
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{tier_str} · {:.1}%",
                                                            aug.win_rate
                                                        ))
                                                        .monospace()
                                                        .size(11.0)
                                                        .color(theme::EMERALD),
                                                    );
                                                    ui.label(
                                                        RichText::new(format!("{:?}", aug.rarity))
                                                            .size(10.0)
                                                            .color(rarity_color),
                                                    );
                                                },
                                            );
                                        });
                                        if let Some(ref note) = aug.synergy_note {
                                            ui.label(
                                                RichText::new(note)
                                                    .size(10.5)
                                                    .color(theme::TEXT_SECONDARY),
                                            );
                                        }
                                    });
                                ui.add_space(4.0);
                            }
                        });
                }
            });
    }
}
