//! Draft view — left/right team rails, Rift hero win-probability band, control strip,
//! suggestion cards grid, and tactical lead / build-sheet handoff.

mod deck;
mod rails;

use diff_graphics::{ImageLookup, champion_region_profile, hatched_bar_image};
use diff_types::{ChampionId, DraftSlot, DraftState, GameMode, Role};
use diff_ui::{
    ACCENT_EMERALD, ACCENT_GOLD, FONT_DISPLAY, FONT_MONO, FONT_SANS, SURFACE_0, SURFACE_1,
    SURFACE_2, SURFACE_3, TEXT_PRIMARY, TEXT_SECONDARY, c, c_alpha, dither_rule, game_icon,
    tier_hex, white_a,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, MouseButton, SharedString, div, img, linear_color_stop, linear_gradient,
    px, relative, svg,
};
use gpui_component::input::Input;
use gpui_component::scroll::Scrollbar;

use crate::data::{fmt_delta, fmt_pct, mode_label, role_icon_path, role_label};
use crate::models::{
    DraftDockSection, DraftPhaseTab, DraftPickerTarget, DraftRuneTab, PaletteMode,
    create_empty_draft, create_sample_draft, draft_view_candidates,
};
use crate::shell::DiffDesktopShell;

pub use crate::views::shared::{
    ability_icon_url, fmt_compact_games as fmt_compact_draft, rune_style_meta as draft_style_meta,
    wr_color as wr_color_draft,
};

const ROLES_FIVE: [Role; 5] = [Role::Top, Role::Jungle, Role::Mid, Role::Adc, Role::Support];

fn loading_url(key: &str) -> String {
    format!("https://ddragon.leagueoflegends.com/cdn/img/champion/loading/{key}_0.jpg")
}

impl DiffDesktopShell {
    pub(crate) fn draft_phase_tab_is_ban(&self) -> bool {
        self.draft_phase_tab == DraftPhaseTab::Ban
    }
}

fn selected_champ_info(
    catalog: &crate::data::CatalogIndex,
    cid: Option<ChampionId>,
) -> Option<diff_types::ChampionSummary> {
    cid.and_then(|id| catalog.champions.get(&id).cloned())
}
