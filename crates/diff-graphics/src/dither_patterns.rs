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
