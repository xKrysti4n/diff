use std::borrow::Cow;

use gpui::{App, AssetSource, Result, SharedString};
use gpui_kit_assets::Assets as KitAssets;

pub const FONT_DISPLAY: &str = "Space Grotesk";
pub const FONT_SANS: &str = "Plus Jakarta Sans";
pub const FONT_MONO: &str = "JetBrains Mono";

static FONT_SPACE_GROTESK: &[u8] = include_bytes!("../assets/fonts/SpaceGrotesk-Bold.ttf");
static FONT_PLUS_JAKARTA: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans.ttf");
static FONT_JETBRAINS_MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono.ttf");

/// Load bundled Obsidian Dither fonts into GPUI's DirectWrite text system.
pub fn load_fonts(cx: &mut App) {
    let fonts = vec![
        Cow::Borrowed(FONT_SPACE_GROTESK),
        Cow::Borrowed(FONT_PLUS_JAKARTA),
        Cow::Borrowed(FONT_JETBRAINS_MONO),
    ];
    if let Err(err) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(error = %err, "Failed to register bundled fonts; falling back to system fonts");
    }
}

/// Shared AssetSource serving embedded `diff` SVGs across all Stage 1 & Stage 2 views,
/// delegating any other path to `gpui_kit_assets::Assets`.
#[derive(Clone, Copy, Default)]
pub struct DiffAssets;

static EMBEDDED_SVGS: &[(&str, &[u8])] = &[
    (
        "diff/brand-mark-base.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 26" fill="currentColor">
  <path d="M1 22 8 4h6L7 22zm9 0 7-18h6l-7 18z"/>
</svg>"##,
    ),
    (
        "diff/brand-mark-accent.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 26" fill="currentColor">
  <path d="M19 22l4-10h6l-4 10z"/>
  <path d="M24.5 8h3v3h-3zM28 4h2v2h-2z"/>
</svg>"##,
    ),
    (
        "diff/role-all.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
  <path d="M8 2v12M2 8h12M3.8 3.8l8.4 8.4M12.2 3.8l-8.4 8.4"/>
</svg>"##,
    ),
    (
        "diff/role-top.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor">
  <path d="M2 2h10l-2.2 2.2H4.2v5.6L2 12V2z"/>
  <path d="M14 14H6l2.2-2.2h3.6V8.2L14 6v8z" opacity="0.3"/>
  <rect x="6.5" y="6.5" width="3" height="3" opacity="0.3"/>
</svg>"##,
    ),
    (
        "diff/role-jungle.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor">
  <path d="M8 2c1.2 2.2 1.8 4.4 1.8 6.5 0 1.8-.6 3.5-1.8 5.5-1.2-2-1.8-3.7-1.8-5.5C6.2 6.4 6.8 4.2 8 2z"/>
  <path d="M3.2 5.2c1.6.9 2.7 2.3 3.1 4.2-1.9-.4-3.2-1.5-3.9-3.1l.8-1.1z"/>
  <path d="M12.8 5.2c-1.6.9-2.7 2.3-3.1 4.2 1.9-.4 3.2-1.5 3.9-3.1l-.8-1.1z"/>
</svg>"##,
    ),
    (
        "diff/role-mid.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor">
  <path d="M12.2 2H14v1.8L3.8 14H2v-1.8L12.2 2z"/>
  <path d="M2 2h5.2L5 4.2H4.2V5L2 7.2V2z" opacity="0.3"/>
  <path d="M14 14H8.8l2.2-2.2h.8V11l2.2-2.2V14z" opacity="0.3"/>
</svg>"##,
    ),
    (
        "diff/role-adc.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor">
  <path d="M14 14H4l2.2-2.2h5.6V6.2L14 4v10z"/>
  <path d="M2 2h8L7.8 4.2H4.2v3.6L2 10V2z" opacity="0.3"/>
  <rect x="6.5" y="6.5" width="3" height="3" opacity="0.3"/>
</svg>"##,
    ),
    (
        "diff/role-support.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="currentColor">
  <path d="M8 2.2l1.6 2.8-1.6 2-1.6-2L8 2.2z"/>
  <path d="M2 5.4h3.6l1.2 2.2-1.6 1.6L2 5.4z"/>
  <path d="M14 5.4h-3.6L9.2 7.6l1.6 1.6L14 5.4z"/>
  <path d="M8 8.2l1.4 5.6H6.6L8 8.2z"/>
</svg>"##,
    ),
    (
        "diff/crest-emerald.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M10 1.5L16.5 6.2L14.8 14.5L10 18.5L5.2 14.5L3.5 6.2L10 1.5ZM10 4.3L6 7.3L7.2 13.3L10 15.6L12.8 13.3L14 7.3L10 4.3Z"/>
  <path d="M10 5.8L12.7 7.9L11.8 12.2L10 13.7L8.2 12.2L7.3 7.9L10 5.8Z" opacity="0.65"/>
</svg>"##,
    ),
    (
        "diff/crest-diamond.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M10 1.5L17 7.2L10 18.5L3 7.2L10 1.5ZM10 4.1L5.6 7.7L10 14.9L14.4 7.7L10 4.1Z"/>
  <path d="M10 5.8L12.8 8.1L10 12.7L7.2 8.1L10 5.8Z" opacity="0.65"/>
</svg>"##,
    ),
    (
        "diff/crest-master.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M10 1.5L16.5 5.5L15.2 14L10 18.5L4.8 14L3.5 5.5L10 1.5ZM10 4.2L5.8 6.9L6.8 12.9L10 15.6L13.2 12.9L14.2 6.9L10 4.2Z"/>
  <path d="M10 5.9L12.6 7.6L11.9 11.9L10 13.6L8.1 11.9L7.4 7.6L10 5.9Z" opacity="0.65"/>
</svg>"##,
    ),
    (
        "diff/crest-unranked.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="currentColor">
  <path d="M10 2L16 6V13.5L10 18L4 13.5V6L10 2ZM10 4.5L6 7.2V12.4L10 15.4L14 12.4V7.2L10 4.5Z"/>
</svg>"##,
    ),
    (
        "diff/icon-swords.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polyline points="14.5 17.5 3 6 3 3 6 3 17.5 14.5"/>
  <line x1="13" x2="19" y1="19" y2="13"/><line x1="16" x2="20" y1="16" y2="20"/><line x1="19" x2="21" y1="21" y2="19"/>
  <polyline points="14.5 6.5 18 3 21 3 21 6 17.5 9.5"/>
  <line x1="5" x2="9" y1="14" y2="18"/><line x1="7" x2="4" y1="17" y2="20"/><line x1="3" x2="5" y1="19" y2="21"/>
</svg>"##,
    ),
    (
        "diff/icon-snowflake.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <line x1="2" x2="22" y1="12" y2="12"/><line x1="12" x2="12" y1="2" y2="22"/>
  <path d="m20 16-4-4 4-4"/><path d="m4 8 4 4-4 4"/>
  <path d="m16 4-4 4-4-4"/><path d="m8 20 4-4 4 4"/>
</svg>"##,
    ),
    (
        "diff/icon-flame.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"/>
</svg>"##,
    ),
    (
        "diff/icon-hexagon.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/>
</svg>"##,
    ),
    (
        "diff/icon-board.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/>
  <rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>
</svg>"##,
    ),
    (
        "diff/icon-table.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <line x1="8" x2="21" y1="6" y2="6"/><line x1="8" x2="21" y1="12" y2="12"/><line x1="8" x2="21" y1="18" y2="18"/>
  <line x1="3" x2="3.01" y1="6" y2="6"/><line x1="3" x2="3.01" y1="12" y2="12"/><line x1="3" x2="3.01" y1="18" y2="18"/>
</svg>"##,
    ),
    (
        "diff/icon-layers.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polygon points="12 2 2 7 12 12 22 7 12 2"/>
  <polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/>
</svg>"##,
    ),
    (
        "diff/icon-search.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>
</svg>"##,
    ),
    (
        "diff/icon-chevron-down.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m6 9 6 6 6-6"/>
</svg>"##,
    ),
    (
        "diff/icon-chevron-right.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m9 18 6-6-6-6"/>
</svg>"##,
    ),
    (
        "diff/icon-check.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M20 6 9 17l-5-5"/>
</svg>"##,
    ),
    (
        "diff/icon-arrow-up.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>
</svg>"##,
    ),
    (
        "diff/icon-arrow-down.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>
</svg>"##,
    ),
    (
        "diff/icon-arrow-left.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>
</svg>"##,
    ),
    (
        "diff/icon-x.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M18 6 6 18"/><path d="m6 6 12 12"/>
</svg>"##,
    ),
    (
        "diff/icon-minus.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 12h14"/>
</svg>"##,
    ),
    (
        "diff/icon-plus.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 12h14"/><path d="M12 5v14"/>
</svg>"##,
    ),
    (
        "diff/icon-square.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="16" height="16" x="4" y="4" rx="2"/>
</svg>"##,
    ),
    (
        "diff/icon-chart.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <line x1="18" x2="18" y1="20" y2="10"/><line x1="12" x2="12" y1="20" y2="4"/><line x1="6" x2="6" y1="20" y2="14"/>
</svg>"##,
    ),
    (
        "diff/icon-anvil.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M7 10H6a4 4 0 0 1-4-4 1 1 0 0 1 1-1h4"/><path d="M7 5a1 1 0 0 1 1-1h13a1 1 0 0 1 1 1 7 7 0 0 1-7 7H8a1 1 0 0 1-1-1z"/>
  <path d="M9 12v5"/><path d="M15 12v5"/><path d="M5 20a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3 1 1 0 0 1-1 1H6a1 1 0 0 1-1-1"/>
</svg>"##,
    ),
    (
        "diff/icon-diamond.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M2.7 10.3a2.41 2.41 0 0 0 0 3.41l7.59 7.59a2.41 2.41 0 0 0 3.41 0l7.59-7.59a2.41 2.41 0 0 0 0-3.41l-7.59-7.59a2.41 2.41 0 0 0-3.41 0Z"/>
  <path d="M12 8v8"/><path d="M8 12h8"/>
</svg>"##,
    ),
    (
        "diff/icon-settings.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="3"/>
  <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>
</svg>"##,
    ),
    (
        "diff/icon-click.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m9 9 5 12 1.774-5.226L21 14 9 9z"/><path d="m16.071 16.071 4.243 4.243"/>
  <path d="m7.188 2.239.777 2.897M5.136 7.965l-2.898-.777M13.95 4.05l-2.122 2.122m-5.657 5.656-2.12 2.122"/>
</svg>"##,
    ),
    (
        "diff/icon-refresh.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>
  <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>
</svg>"##,
    ),
    (
        "diff/icon-pin.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>
</svg>"##,
    ),
    (
        "diff/icon-download.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" x2="12" y1="15" y2="3"/>
</svg>"##,
    ),
    (
        "diff/icon-sparkles.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/>
</svg>"##,
    ),
    (
        "diff/icon-ban.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="10"/><path d="m4.9 4.9 14.2 14.2"/>
</svg>"##,
    ),
    (
        "diff/icon-keyboard.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="20" height="16" x="2" y="4" rx="2"/><path d="M6 8h.01M10 8h.01M14 8h.01M18 8h.01M8 12h.01M12 12h.01M16 12h.01M7 16h10"/>
</svg>"##,
    ),
    (
        "diff/icon-message.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/><path d="M12 7v6"/><path d="M9 10h6"/>
</svg>"##,
    ),
    (
        "diff/icon-play.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polygon points="6 3 20 12 6 21 6 3"/>
</svg>"##,
    ),
    (
        "diff/icon-lock.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>
</svg>"##,
    ),
    (
        "diff/icon-send.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m22 2-7 20-4-9-9-4Z"/><path d="M22 2 11 13"/>
</svg>"##,
    ),
    (
        "diff/icon-rotate.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>
</svg>"##,
    ),
    (
        "diff/icon-chevrons.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m7 15 5 5 5-5"/><path d="m7 9 5-5 5 5"/>
</svg>"##,
    ),
    (
        "diff/icon-gamepad.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <line x1="6" x2="10" y1="11" y2="11"/><line x1="8" x2="8" y1="9" y2="13"/>
  <line x1="15" x2="15.01" y1="12" y2="12"/><line x1="18" x2="18.01" y1="10" y2="10"/>
  <path d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z"/>
</svg>"##,
    ),
    (
        "diff/icon-arrow-right.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>
</svg>"##,
    ),
    (
        "diff/icon-arrow-up-right.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M7 7h10v10"/><path d="M7 17 17 7"/>
</svg>"##,
    ),
    (
        "diff/icon-chevron-left.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m15 18-6-6 6-6"/>
</svg>"##,
    ),
    (
        "diff/icon-box.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/>
  <path d="m3.3 7 8.7 5 8.7-5"/><path d="M12 22V12"/>
</svg>"##,
    ),
    (
        "diff/icon-external-link.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
</svg>"##,
    ),
    (
        "diff/icon-pencil.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z"/>
</svg>"##,
    ),
    (
        "diff/icon-pin-off.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M12 17v5"/><path d="M15 9.34V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H7.89"/><path d="m2 2 20 20"/><path d="M9 9v1.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h11"/>
</svg>"##,
    ),
    (
        "diff/icon-trending-up.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <polyline points="22 7 13.5 15.5 8.5 10.5 2 17"/><polyline points="16 7 22 7 22 13"/>
</svg>"##,
    ),
    (
        "diff/icon-lock-open.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>
</svg>"##,
    ),
    (
        "diff/icon-trash.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>
</svg>"##,
    ),
    (
        "diff/icon-circle-dot.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="1"/>
</svg>"##,
    ),
    (
        "diff/icon-lock-keyhole.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>
</svg>"##,
    ),
    (
        "diff/icon-swap.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M16 4l4 4-4 4"/><path d="M4 8h16"/>
  <path d="M8 20l-4-4 4-4"/><path d="M20 16H4"/>
</svg>"##,
    ),
    (
        "diff/icon-undo.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"/>
</svg>"##,
    ),
    (
        "diff/icon-redo.svg",
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="m15 14 5-5-5-5"/><path d="M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"/>
</svg>"##,
    ),
];

impl AssetSource for DiffAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = EMBEDDED_SVGS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        KitAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = EMBEDDED_SVGS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect();
        if let Ok(mut kit) = KitAssets.list(path) {
            out.append(&mut kit);
        }
        Ok(out)
    }
}
