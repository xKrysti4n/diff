//! Shared presentation helpers consolidated across desktop views (builds, draft deck,
//! draft sheet, tier list, augments).

use diff_types::SkillKey;
use diff_ui::c;
use gpui::Hsla;

/// Returns `(display_name, accent_hex, cdragon_icon_filename)` for a LoL rune tree style ID.
pub fn rune_style_meta(style_id: u32) -> (&'static str, u32, &'static str) {
    match style_id {
        8000 => ("Precision", 0xe6b968, "7201_precision.png"),
        8100 => ("Domination", 0xf87171, "7200_domination.png"),
        8200 => ("Sorcery", 0x818cf8, "7202_sorcery.png"),
        8300 => ("Inspiration", 0x38bdf8, "7203_whimsy.png"),
        8400 => ("Resolve", 0x4ade80, "7204_resolve.png"),
        _ => ("Runes", 0xa1a1aa, "7201_precision.png"),
    }
}

/// CommunityDragon URL for a rune tree style icon.
pub fn cdragon_style_icon_url(style_id: u32) -> String {
    let (_, _, file) = rune_style_meta(style_id);
    format!(
        "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/{file}"
    )
}

/// Compact game-count formatter (`1.2M`, `145k`, `12.4k`, `840`).
pub fn fmt_compact_games(games: u32) -> String {
    if games >= 1_000_000 {
        format!("{:.1}M", games as f32 / 1_000_000.0)
    } else if games >= 100_000 {
        format!("{:.0}k", games as f32 / 1_000.0)
    } else if games >= 1_000 {
        format!("{:.1}k", games as f32 / 1_000.0)
    } else {
        games.to_string()
    }
}

/// Semantic win-rate tone matching the Obsidian Dither design tokens.
pub fn wr_color(wr: f32) -> Hsla {
    if wr >= 51.5 {
        c(0x60a5fa)
    } else if wr < 49.5 {
        c(0xf87171)
    } else {
        c(0xe4e4e7)
    }
}

/// Normalizes a patch string (e.g. `"16.24"` -> `"16.24.1"`) for DDragon asset URLs.
pub fn normalize_ddragon_patch(patch: &str) -> String {
    let p = patch.trim();
    if p.is_empty() || p == "—" {
        "15.24.1".into()
    } else if p.matches('.').count() == 1 {
        format!("{p}.1")
    } else {
        p.to_string()
    }
}

/// Resolves a champion ability icon URL on Data Dragon for Q/W/E/R.
pub fn ability_icon_url(champ_key: Option<&str>, patch: &str, skill: SkillKey) -> Option<String> {
    let key = champ_key?;
    let p = normalize_ddragon_patch(patch);
    let letter = match skill {
        SkillKey::Q => "Q",
        SkillKey::W => "W",
        SkillKey::E => "E",
        SkillKey::R => "R",
    };
    Some(format!(
        "https://ddragon.leagueoflegends.com/cdn/{p}/img/spell/{key}{letter}.png"
    ))
}
