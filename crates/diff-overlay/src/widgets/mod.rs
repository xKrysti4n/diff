pub mod augment_cards_widget;
pub mod augment_widget;
pub mod build_widget;
pub mod champ_select_widget;
pub mod dither;
pub mod status_bar;

use egui_winit::egui::{self, Color32, CornerRadius, Stroke};

use crate::state::OverlayState;

pub trait OverlayWidget {
    #[allow(dead_code)]
    fn id(&self) -> &'static str;
    fn ui(&mut self, ctx: &egui::Context, state: &mut OverlayState);
    fn on_match_ended(&mut self) {}
}

/// Shared matte graphite palette constants (aligned with apps/diff-app).
pub mod theme {
    use egui_winit::egui::Color32;

    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 243);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(161, 161, 170);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(113, 113, 122);

    pub const GOLD: Color32 = Color32::from_rgb(230, 185, 104);
    pub const SKY: Color32 = Color32::from_rgb(96, 165, 250);
    pub const EMERALD: Color32 = Color32::from_rgb(74, 222, 128);
    #[allow(dead_code)]
    pub const ROSE: Color32 = Color32::from_rgb(229, 115, 115);
    pub const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);
}

/// Applies the calm matte graphite palette (`#111114` / `#18181C`) and loads crisp native
/// League-aligned fonts (Georgia Bold for tier letters, Segoe UI Semibold for stats/UI).
pub fn configure_theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    #[cfg(windows)]
    {
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\georgiab.ttf") {
            fonts.font_data.insert(
                "hex_serif".into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts.families.insert(
                egui::FontFamily::Name("hex_serif".into()),
                vec!["hex_serif".into()],
            );
        }
        if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
            fonts.font_data.insert(
                "hex_ui".into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                prop.insert(0, "hex_ui".into());
            }
            fonts.families.insert(
                egui::FontFamily::Name("hex_stat".into()),
                vec!["hex_ui".into()],
            );
        }
    }

    // Ensure named families always exist even on non-Windows or missing font files
    fonts
        .families
        .entry(egui::FontFamily::Name("hex_serif".into()))
        .or_insert_with(|| vec!["Ubuntu-Light".into()]);
    fonts
        .families
        .entry(egui::FontFamily::Name("hex_stat".into()))
        .or_insert_with(|| vec!["Ubuntu-Light".into()]);

    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgba_unmultiplied(17, 17, 20, 236);
    visuals.panel_fill = Color32::from_rgba_unmultiplied(17, 17, 20, 228);
    visuals.window_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(20, 20, 24);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme::TEXT_PRIMARY);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(24, 24, 29);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(35, 35, 42);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(242, 242, 243, 28);
    visuals.selection.stroke = Stroke::new(1.0, theme::TEXT_PRIMARY);
    ctx.set_visuals(visuals);
}
