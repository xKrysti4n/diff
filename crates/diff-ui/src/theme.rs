use diff_types::{AugmentRarity, RankTier, Tier};
use gpui::{App, Hsla, Rgba, hsla, rgb, rgba};
use gpui_component::theme::{Theme, ThemeMode};

// ── OBSIDIAN DITHER DESIGN TOKENS (DESIGN.md + shell.css + tierlist.css) ──

pub const SURFACE_0: u32 = 0x09090b;
pub const SURFACE_1: u32 = 0x0e0f14;
pub const SURFACE_2: u32 = 0x14151c;
pub const SURFACE_3: u32 = 0x1c1e28;

pub const TEXT_PRIMARY: u32 = 0xf4f4f6;
pub const TEXT_SECONDARY: u32 = 0xa1a1aa;
pub const TEXT_LOW: u32 = 0x85858f;
pub const TEXT_MUTED: u32 = 0x71717a;
pub const TEXT_DIM: u32 = 0x52525b;
pub const TEXT_STAT: u32 = 0xd4d4d8;
pub const TEXT_NEUTRAL_WR: u32 = 0xe4e4e7;

pub const ACCENT_GOLD: u32 = 0xe6b968;
pub const ACCENT_SKY: u32 = 0x60a5fa;
pub const ACCENT_ICE: u32 = 0x93c5fd;
pub const ACCENT_RED: u32 = 0xf87171;
pub const ACCENT_EMERALD: u32 = 0x4ade80;
pub const ACCENT_VIOLET: u32 = 0xa78bfa;
pub const DANGER_CLOSE: u32 = 0xdc2626;

pub const TIER_S_PLUS: u32 = 0xe5b85c;
pub const TIER_S: u32 = 0xa78bfa;
pub const TIER_A: u32 = 0x5eead4;
pub const TIER_B: u32 = 0xa1a1aa;
pub const TIER_C: u32 = 0xd9895b;
pub const TIER_D: u32 = 0xe06c75;

// ── PATYNA TIER LIST DESIGN TOKENS (docs/patyna.md + patyna-live / patyna-table) ──

pub const PATYNA_BASE: u32 = 0x0B1917;
pub const PATYNA_COAL: u32 = 0x091412;
pub const PATYNA_RAISED: u32 = 0x0F221F;
pub const PATYNA_SURFACE: u32 = 0x152F29;
pub const PATYNA_HOVER: u32 = 0x2A453E;
pub const PATYNA_ACCENT: u32 = 0x66E5B2;
pub const PATYNA_TEXT_PRIMARY: u32 = 0xEFF7E9;
pub const PATYNA_TEXT_SECONDARY: u32 = 0xA2BEB6;
pub const PATYNA_TEXT_NUM: u32 = 0xC7D9CE;
pub const PATYNA_TEXT_MUTED: u32 = 0x739289;
pub const PATYNA_TIER_S_PLUS: u32 = 0xFFCB83;
pub const PATYNA_WR_WEAK: u32 = 0xFFB387;
pub const PATYNA_GOLD_TEXT: u32 = 0xD4BE91;
pub const PATYNA_GOLD_COIN: u32 = 0xDBB875;
pub const PATYNA_SELECTED_CARD: u32 = 0x1B4237;
pub const PATYNA_SELECTED_ROW: u32 = 0x153A30;
pub const PATYNA_IMPORT_BG: u32 = 0x1B3C33;
pub const PATYNA_MID_TOP: u32 = 0x0F231F;
pub const PATYNA_MID_BOT: u32 = 0x0C1C19;
pub const PATYNA_POPUP_BG: u32 = 0x102722;
pub const PATYNA_SKILL_CELL: u32 = 0x0B1C19;
pub const PATYNA_SKILL_UP_BG: u32 = 0x215947;
pub const PATYNA_SKILL_UP_FG: u32 = 0xA0F4D0;
pub const PATYNA_SKILL_ULT_BG: u32 = 0x52422E;
pub const PATYNA_SKILL_TRACK_BG: u32 = 0x1D3932;

#[inline]
pub fn patyna_popup_border() -> Hsla {
    c_alpha(0xB0F3DB, 0.14)
}

#[inline]
pub fn patyna_border() -> Hsla {
    c_alpha(PATYNA_TEXT_SECONDARY, 0.184)
}

#[inline]
pub fn patyna_border_seam() -> Hsla {
    c_alpha(PATYNA_TEXT_SECONDARY, 0.11)
}

#[inline]
pub fn patyna_frame() -> Hsla {
    c_alpha(PATYNA_TEXT_SECONDARY, 0.25)
}

#[inline]
pub fn patyna_selected() -> Hsla {
    c_alpha(PATYNA_ACCENT, 0.085)
}

#[inline]
pub fn patyna_tier_hex(tier: Tier) -> u32 {
    match tier {
        Tier::SPlus => PATYNA_TIER_S_PLUS,
        Tier::S => 0xB8A6FF,
        Tier::A => PATYNA_ACCENT,
        Tier::B => PATYNA_TEXT_SECONDARY,
        Tier::C => 0xE6A972,
        Tier::D => PATYNA_WR_WEAK,
    }
}

#[inline]
pub fn patyna_wr_tone(wr: f32) -> Hsla {
    if wr >= 51.5 {
        c(PATYNA_ACCENT)
    } else if wr < 49.5 {
        c(PATYNA_WR_WEAK)
    } else {
        c(PATYNA_TEXT_NUM)
    }
}

#[inline]
pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

#[inline]
pub fn c_alpha(hex: u32, alpha: f32) -> Hsla {
    let mut base: Rgba = rgb(hex);
    base.a = alpha;
    base.into()
}

#[inline]
pub fn white_a(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

#[inline]
pub fn black_a(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 0.0, alpha)
}

#[inline]
pub fn border_line() -> Hsla {
    white_a(0.085)
}

#[inline]
pub fn border_seam() -> Hsla {
    white_a(0.057)
}

#[inline]
pub fn border_high() -> Hsla {
    white_a(0.14)
}

#[inline]
pub fn tier_hex(tier: Tier) -> u32 {
    match tier {
        Tier::SPlus => TIER_S_PLUS,
        Tier::S => TIER_S,
        Tier::A => TIER_A,
        Tier::B => TIER_B,
        Tier::C => TIER_C,
        Tier::D => TIER_D,
    }
}

#[inline]
pub fn rarity_hex(rarity: AugmentRarity) -> u32 {
    match rarity {
        AugmentRarity::Prismatic => 0xc4b5fd,
        AugmentRarity::Gold => ACCENT_GOLD,
        AugmentRarity::Silver => 0xd4d4d8,
    }
}

#[inline]
pub fn rune_style_hex(style_id: u32) -> u32 {
    match style_id {
        8000 => 0xe6b968, // Precision
        8100 => 0xf87171, // Domination
        8200 => 0x818cf8, // Sorcery
        8300 => 0x38bdf8, // Inspiration
        8400 => 0x4ade80, // Resolve
        _ => TEXT_SECONDARY,
    }
}

#[inline]
pub fn rune_style_name(style_id: u32) -> &'static str {
    match style_id {
        8000 => "Precision",
        8100 => "Domination",
        8200 => "Sorcery",
        8300 => "Inspiration",
        8400 => "Resolve",
        _ => "Runes",
    }
}

#[inline]
pub fn rank_crest_color(rank: RankTier) -> Hsla {
    match rank {
        RankTier::EmeraldPlus => c(0x34d399),
        RankTier::DiamondPlus => c(0x60a5fa),
        RankTier::MasterPlus => c(0xc084fc),
        RankTier::All => c(0x85858f),
    }
}

#[inline]
pub fn wr_tone(wr: f32) -> Hsla {
    if wr >= 51.5 {
        c(ACCENT_SKY)
    } else if wr < 49.5 {
        c(ACCENT_RED)
    } else {
        c(TEXT_NEUTRAL_WR)
    }
}

#[inline]
pub fn delta_tone(delta: f32) -> Hsla {
    if delta >= 0.5 {
        c(ACCENT_EMERALD)
    } else if delta <= -0.5 {
        c(ACCENT_RED)
    } else {
        c(TEXT_NEUTRAL_WR)
    }
}

/// Align `gpui-component`'s global dark theme with Obsidian Dither tokens.
pub fn apply_obsidian_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let theme = Theme::global_mut(cx);
    theme.font_family = crate::assets::FONT_SANS.into();
    theme.mono_font_family = crate::assets::FONT_MONO.into();
    theme.colors.background = c(SURFACE_0);
    theme.colors.foreground = c(TEXT_PRIMARY);
    theme.colors.muted = c(SURFACE_2);
    theme.colors.muted_foreground = c(TEXT_SECONDARY);
    theme.colors.popover = c(SURFACE_1);
    theme.colors.popover_foreground = c(TEXT_PRIMARY);
    theme.colors.border = border_line();
    theme.colors.input = border_line();
    theme.colors.ring = c(ACCENT_ICE);
    theme.colors.primary = c(TEXT_PRIMARY);
    theme.colors.primary_foreground = c(SURFACE_0);
    theme.colors.secondary = c(SURFACE_2);
    theme.colors.secondary_foreground = c(TEXT_PRIMARY);
    theme.colors.accent = c(SURFACE_3);
    theme.colors.accent_foreground = c(TEXT_PRIMARY);
    theme.colors.title_bar = c(SURFACE_1);
    theme.colors.title_bar_border = border_line();
    theme.colors.scrollbar = rgba(0x00000000).into();
    theme.colors.scrollbar_thumb = c(SURFACE_3);
    theme.colors.scrollbar_thumb_hover = white_a(0.24);
    theme.colors.selection = c_alpha(ACCENT_ICE, 0.25);
    theme.colors.caret = c(TEXT_PRIMARY);
}
