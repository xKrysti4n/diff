//! Cached procedural Obsidian Dither micro-textures matching Tauri's CSS motifs:
//! - `.dither-rule` (3x3 px dot divider, neutral or accented with horizontal fade)
//! - `.ds-mast::before` / `.tl-mast::before` / `.bv-hero::before` (4x4 px faded dot-matrix grain)
//! - `.tl-tiercell::before` (4x4 px diagonal tier-colored dot matrix)
//! - `.bv-choice.is-on::before` / `.df-variant.is-on::before` (accented corner/left dot matrix)
//! - `.df-odds-proj.is-gain` / `.is-loss` (120deg hatched delta bar)

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage};
use smallvec::SmallVec;

fn rgb_from_hex(hex: u32) -> (u8, u8, u8) {
    (
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

fn to_render_image(img: RgbaImage) -> Arc<RenderImage> {
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

type DitherRuleCache = Mutex<HashMap<(u32, u8, bool), Arc<RenderImage>>>;
type AccentDitherCache = Mutex<HashMap<(u32, bool), Arc<RenderImage>>>;
type PatynaRailCache = Mutex<HashMap<(u32, u8, u8, u32), Arc<RenderImage>>>;

/// `.dither-rule`: 3px tall dot-matrix divider (3x3 px pitch) with optional horizontal edge fade.
pub fn dither_rule_image(color_hex: u32, max_alpha: f32, fade_edges: bool) -> Arc<RenderImage> {
    static CACHE: OnceLock<DitherRuleCache> = OnceLock::new();
    let alpha_key = (max_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = map.lock().unwrap().get(&(color_hex, alpha_key, fade_edges)) {
        return Arc::clone(hit);
    }

    let w = 720u32;
    let h = 3u32;
    let (r, g, b) = rgb_from_hex(color_hex);
    let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    for y in 0..h {
        if y != 1 {
            continue;
        }
        for x in (0..w).step_by(3) {
            let nx = x as f32 / w as f32;
            let mask = if fade_edges {
                let edge = (nx / 0.14).min((1.0 - nx) / 0.14).clamp(0.0, 1.0);
                edge * edge
            } else {
                1.0
            };
            let a = (max_alpha * mask * 255.0).round().clamp(0.0, 255.0) as u8;
            if a > 0 {
                img.put_pixel(x, y, Rgba([b, g, r, a]));
            }
        }
    }

    let ri = to_render_image(img);
    map.lock()
        .unwrap()
        .insert((color_hex, alpha_key, fade_edges), Arc::clone(&ri));
    ri
}

/// `.ds-mast::before` / `.tl-mast::before` / `.bv-hero::before`:
/// 4x4 px Obsidian dot-matrix grain fading smoothly from left (`0%..42%`) to transparent (`75%`).
pub fn masthead_dither_grain_image() -> Arc<RenderImage> {
    static IMG: OnceLock<Arc<RenderImage>> = OnceLock::new();
    Arc::clone(IMG.get_or_init(|| {
        let w = 640u32;
        let h = 144u32;
        let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
        for y in (1..h).step_by(4) {
            for x in (1..w).step_by(4) {
                let nx = x as f32 / w as f32;
                let mask = if nx < 0.42 {
                    0.55 + 0.45 * (nx / 0.42)
                } else {
                    (1.0 - (nx - 0.42) / 0.34).clamp(0.0, 1.0)
                };
                let a = (mask * 22.0).round().clamp(0.0, 255.0) as u8;
                if a > 0 {
                    img.put_pixel(x, y, Rgba([255, 255, 255, a]));
                }
            }
        }
        to_render_image(img)
    }))
}

/// `.tl-tiercell::before`: 4x4 px diagonal dot-matrix in the tier's color (S+ gold, S violet, etc.).
pub fn tier_cell_dither_image(tier_hex: u32) -> Arc<RenderImage> {
    static CACHE: OnceLock<Mutex<HashMap<u32, Arc<RenderImage>>>> = OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = map.lock().unwrap().get(&tier_hex) {
        return Arc::clone(hit);
    }

    let w = 88u32;
    let h = 220u32;
    let (r, g, b) = rgb_from_hex(tier_hex);
    let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    for y in (1..h).step_by(4) {
        let ny = y as f32 / h as f32;
        for x in (1..w).step_by(4) {
            let nx = x as f32 / w as f32;
            // Matches `linear-gradient(125deg, #000 0%, transparent 45%, transparent 66%, #000 122%)`
            let diag = nx * 0.72 + ny * 0.28;
            let top_l = ((0.52 - diag) / 0.52).clamp(0.0, 1.0);
            let bot_r = ((diag - 0.62) / 0.50).clamp(0.0, 1.0);
            let mask = (top_l * top_l).max(bot_r * bot_r);
            let a = (mask * 72.0).round().clamp(0.0, 255.0) as u8;
            if a > 0 {
                img.put_pixel(x, y, Rgba([b, g, r, a]));
            }
        }
    }

    let ri = to_render_image(img);
    map.lock().unwrap().insert(tier_hex, Arc::clone(&ri));
    ri
}

fn patyna_rail_max_rows(variant: u8) -> u32 {
    match variant {
        0 => 104, // S+ : tall twin-spire crown cascade (416 px logical)
        1 => 94,  // S  : sweeping S-wave crest (376 px logical)
        2 => 84,  // A  : faceted emerald peak (336 px logical)
        3 => 72,  // B  : classic diagonal cascade (288 px logical)
        4 => 60,  // C  : reversed gentle drift (240 px logical)
        _ => 48,  // D  : low understated horizon mist (192 px logical)
    }
}

/// Computes quantized Bayer grid row count and exact rendered pixel height `(rows, render_h)`
/// so the rail dither keeps square 3x3 px cells and never collides with the tier letter on short
/// 1-3 row tiers (e.g. role-filtered Board or narrow search results).
pub fn patyna_rail_dither_layout(variant: u8, rail_w: f32, avail_h: f32) -> (u32, f32) {
    let max_rows = patyna_rail_max_rows(variant);
    let pitch = 4.0 * (rail_w.max(24.0) / 76.0);
    if avail_h < pitch * 3.0 {
        return (0, 0.0);
    }
    let raw_rows = (avail_h / pitch).floor() as u32;
    let rows = if raw_rows >= max_rows {
        max_rows
    } else {
        ((raw_rows / 4) * 4).clamp(4, max_rows)
    };
    (rows, rows as f32 * pitch)
}

/// Logical `height / width` aspect ratio for a Patyna tier rail dither variant (`0 = S+` .. `5 = D`).
pub fn patyna_rail_dither_aspect(variant: u8) -> f32 {
    (patyna_rail_max_rows(variant) * 4) as f32 / 76.0
}

/// Patyna Tier Rail cascading 4x4 Bayer dither with distinct motif & adaptive row count per tier
/// (`0 = S+` .. `5 = D`). Uses a 19-column grid of crisp 3x3 px squares at 4 px pitch (upscaled 2x).
pub fn patyna_rail_dither_image(
    tier_hex: u32,
    opacity: f32,
    variant: u8,
    rows: u32,
) -> Arc<RenderImage> {
    static CACHE: OnceLock<PatynaRailCache> = OnceLock::new();
    const BAYER: [f64; 16] = [
        0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0,
    ];

    let variant = variant.min(5);
    let rows = rows.clamp(4, patyna_rail_max_rows(variant));
    let alpha_u8 = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = map
        .lock()
        .unwrap()
        .get(&(tier_hex, alpha_u8, variant, rows))
    {
        return Arc::clone(hit);
    }

    let cols = 19u32;
    let logical_w = cols * 4;
    let logical_h = rows * 4;
    let scale = 2u32;
    let (r, g, b) = rgb_from_hex(tier_hex);
    let px = Rgba([b, g, r, alpha_u8]);
    let mut img = RgbaImage::from_pixel(logical_w * scale, logical_h * scale, Rgba([0, 0, 0, 0]));

    let rows_m1 = (rows - 1).max(1) as f64;
    let solid_base = (rows / 14).clamp(1, 7);
    let compact_gain = if rows <= 8 { 0.84 } else { 1.0 };

    for i in 0..cols {
        let if64 = i as f64;
        let nx = if64 / (cols - 1) as f64;
        for j in 0..rows {
            let jf64 = j as f64;
            let ny = jf64 / rows_m1;
            let allow_cut = rows >= 12 && j < rows - solid_base;

            let (mut t, exp) = match variant {
                // 0 (S+): Tall regal crown spire with subtle side pinnacles & carved golden shafts
                0 => {
                    let center_dist = (nx - 0.5).abs() * 2.0;
                    let crown = 0.22 * (1.0 - center_dist).powf(1.25)
                        + 0.13 * (nx * std::f64::consts::TAU).cos().abs();
                    let mut v = (ny * 1.06 + crown - 0.10).clamp(0.0, 1.15);
                    if allow_cut && (if64 * 1.15 - jf64 * 0.35).rem_euclid(11.0) < 2.2 {
                        v *= 0.48;
                    }
                    (v, 2.15)
                }
                // 1 (S): Sweeping luminous S-wave crest rising left-to-right with ribbon clefts
                1 => {
                    let wave =
                        0.13 * (nx * std::f64::consts::PI * 1.45 + ny * 3.1).sin() + 0.18 * nx;
                    let mut v = (ny * 1.05 + wave - 0.04).clamp(0.0, 1.12);
                    if allow_cut && (if64 + jf64 * 0.52).rem_euclid(14.0) < 3.4 {
                        v *= 0.42;
                    }
                    (v, 2.2)
                }
                // 2 (A): Faceted crystalline ridge peaking off-center with crisp counter-diagonals
                2 => {
                    let peak = 0.28 * (1.0 - ((nx - 0.68).abs() * 1.45).min(1.0));
                    let mut v = (ny * 1.04 + peak - 0.08).clamp(0.0, 1.10);
                    if allow_cut && (if64 * 1.3 - jf64 * 0.55).rem_euclid(13.0) < 3.1 {
                        v *= 0.40;
                    }
                    (v, 2.25)
                }
                // 3 (B): Signature Patyna diagonal cascade (normalized for all heights)
                3 => {
                    let mut v = (ny * 0.96 + nx * 0.16).clamp(0.0, 1.08);
                    if allow_cut && ((if64 + jf64 * 0.45) % 16.0) < 4.0 {
                        v *= 0.41;
                    }
                    (v, 2.45)
                }
                // 4 (C): Reversed left-sloping cascade (normalized for all heights)
                4 => {
                    let rev_i = (cols - 1) as f64 - if64;
                    let mut v = (ny * 0.96 + (1.0 - nx) * 0.16).clamp(0.0, 1.08);
                    if allow_cut && ((rev_i + jf64 * 0.42) % 15.0) < 3.8 {
                        v *= 0.43;
                    }
                    (v, 2.5)
                }
                // 5 (D): Compact understated horizon mist
                _ => {
                    let swell = 0.08 * (nx * std::f64::consts::TAU).sin();
                    let mut v = (ny + swell).clamp(0.0, 1.05);
                    if allow_cut && ((if64 * 0.8 + jf64 * 0.6) % 12.0) < 2.6 {
                        v *= 0.46;
                    }
                    (v, 2.65)
                }
            };

            t = (t * compact_gain).max(0.0);
            let threshold = BAYER[((i % 4) + (j % 4) * 4) as usize] + 0.52;
            if threshold < 16.0 * t.powf(exp) {
                let bx = i * 4;
                let by = j * 4;
                for dy in 0..3u32 {
                    for dx in 0..3u32 {
                        let lx = bx + dx;
                        let ly = by + dy;
                        for sy in 0..scale {
                            for sx in 0..scale {
                                img.put_pixel(lx * scale + sx, ly * scale + sy, px);
                            }
                        }
                    }
                }
            }
        }
    }

    let ri = to_render_image(img);
    map.lock()
        .unwrap()
        .insert((tier_hex, alpha_u8, variant, rows), Arc::clone(&ri));
    ri
}

/// `.bv-choice.is-on::before` / `.df-variant.is-on::before`:
/// 4x4 px accented dot-matrix texture (`top_right = true` for Build cards, `false` for left-fade rows).
pub fn accent_dither_overlay_image(accent_hex: u32, top_right: bool) -> Arc<RenderImage> {
    static CACHE: OnceLock<AccentDitherCache> = OnceLock::new();
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = map.lock().unwrap().get(&(accent_hex, top_right)) {
        return Arc::clone(hit);
    }

    let w = 260u32;
    let h = 92u32;
    let (r, g, b) = rgb_from_hex(accent_hex);
    let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    for y in (1..h).step_by(4) {
        let ny = y as f32 / h as f32;
        for x in (1..w).step_by(4) {
            let nx = x as f32 / w as f32;
            let mask = if top_right {
                // 215deg corner glow from top-right
                let d = (1.0 - nx) * 0.65 + ny * 0.55;
                ((0.58 - d) / 0.58).clamp(0.0, 1.0).powi(2)
            } else {
                // 95deg left-to-right fade for active Draft build row
                ((0.72 - nx) / 0.72).clamp(0.0, 1.0).powi(2)
            };
            let a = (mask * 54.0).round().clamp(0.0, 255.0) as u8;
            if a > 0 {
                img.put_pixel(x, y, Rgba([b, g, r, a]));
            }
        }
    }

    let ri = to_render_image(img);
    map.lock()
        .unwrap()
        .insert((accent_hex, top_right), Arc::clone(&ri));
    ri
}

/// `.df-odds-proj.is-gain` / `.is-loss`: 120deg diagonal hatched bar texture (3px bright / 3px dark).
pub fn hatched_bar_image(is_gain: bool) -> Arc<RenderImage> {
    static GAIN: OnceLock<Arc<RenderImage>> = OnceLock::new();
    static LOSS: OnceLock<Arc<RenderImage>> = OnceLock::new();
    let slot = if is_gain { &GAIN } else { &LOSS };
    Arc::clone(slot.get_or_init(|| {
        let w = 180u32;
        let h = 8u32;
        let (c1, c2) = if is_gain {
            (rgb_from_hex(0x61eab3), rgb_from_hex(0x2d7a5b))
        } else {
            (rgb_from_hex(0xfb7185), rgb_from_hex(0x9f2b3f))
        };
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                // 120deg diagonal stripe with 6px period (3px bright, 3px dark)
                let phase = ((x as i32) + ((y as i32) * 2)).rem_euclid(6);
                let (r, g, b) = if phase < 3 { c1 } else { c2 };
                img.put_pixel(x, y, Rgba([b, g, r, 255]));
            }
        }
        to_render_image(img)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patyna_rail_dither_variants_scale_down_by_tier_and_differ() {
        let aspects: Vec<f32> = (0..=5).map(patyna_rail_dither_aspect).collect();
        for win in aspects.windows(2) {
            assert!(
                win[0] > win[1],
                "Higher tier rail dither must be taller: {aspects:?}"
            );
        }
        // Verify each variant generates a valid RenderImage with distinct full dimensions
        let sizes: Vec<(u32, u32)> = (0..=5)
            .map(|v| {
                let (rows, _) = patyna_rail_dither_layout(v, 76.0, 500.0);
                let ri = patyna_rail_dither_image(0x66E5B2, 0.72, v, rows);
                let sz = ri.size(0);
                (sz.width.0 as u32, sz.height.0 as u32)
            })
            .collect();
        assert_eq!(sizes[0], (152, 832));
        assert_eq!(sizes[1], (152, 752));
        assert_eq!(sizes[2], (152, 672));
        assert_eq!(sizes[3], (152, 576));
        assert_eq!(sizes[4], (152, 480));
        assert_eq!(sizes[5], (152, 384));

        // Short 1-2 row tier packs must clamp cleanly so pixels never collide with the tier letter
        let (short_rows, short_h) = patyna_rail_dither_layout(0, 76.0, 66.0);
        assert_eq!(short_rows, 16);
        assert!(short_h <= 66.0);
        let (tiny_rows, tiny_h) = patyna_rail_dither_layout(1, 76.0, 18.0);
        assert_eq!(tiny_rows, 4);
        assert!(tiny_h <= 18.0);
    }
}
