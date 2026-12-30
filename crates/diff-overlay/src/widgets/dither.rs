//! Pre-baked animated GPU textures for ordered Bayer 4x4 dithering.
//!
//! Uses a 6-tier RPG loot rarity color scale (no text/letters needed):
//! - D (Common):    grey   `#808690`
//! - C (Uncommon):  green  `#4ad254`
//! - B (Rare):      blue   `#20a8f8`
//! - A (Epic):      purple `#9e42ff`
//! - S (Legendary): orange `#ffa420`
//! - S+ (Mythic):   red    `#f53040` (best pick)
//!
//! Generates an 8-frame looping shimmer cycle per tier once on first use and uploads with
//! `TextureOptions::NEAREST` so every pixel renders razor-sharp with ~0 CPU cost per frame.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use diff_types::Tier;
use egui_winit::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

// Reference pixels at 1080p, calibrated against the inner dark card well:
// - Full inner width: 256 px (|dx| <= 128), 2x2 px square Bayer texels (128 wide)
// - Bottom of center notch: y = 698 (b = 0)
// - Horizontal gold shoulders: y = 689 (b = 9)
// - Outer 45-degree corners: |dx| - b <= 89.5 (y = 659..689)
// - Inner 45-degree notch bevels: |dx| - b <= 41.5 (y = 689..698)
pub const CARD_WIDTH: f32 = 256.0;
pub const CARD_INNER_BOTTOM: f32 = 698.0;
pub const CARD_TEX_W: usize = 128;
const OUTER_WALL_HALF_W: f32 = 128.0;
const OUTER_BEVEL_LIMIT: f32 = 89.5;
const SHOULDER_HEIGHT: f32 = 9.0;
const NOTCH_BEVEL_LIMIT: f32 = 41.5;

/// Signed clearance (in 1080p reference pixels) from the inner gold card trim.
/// Positive values lie strictly inside the dark card well; negative values cross the trim.
pub fn card_interior_clearance(ax: f32, above_bottom: f32) -> f32 {
    let wall = OUTER_WALL_HALF_W - ax;
    let outer_bevel = (OUTER_BEVEL_LIMIT - (ax - above_bottom)) * std::f32::consts::FRAC_1_SQRT_2;
    let shoulder = above_bottom - SHOULDER_HEIGHT;
    let notch_bevel = (NOTCH_BEVEL_LIMIT - (ax - above_bottom)) * std::f32::consts::FRAC_1_SQRT_2;
    wall.min(outer_bevel).min(shoulder.max(notch_bevel))
}

pub const DITHER_FRAMES: usize = 16;

fn spark_hash(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// Visual specification for the 6-tier RPG rarity Bayer 4x4 dithering.
#[derive(Debug, Clone, Copy)]
pub struct TierVisual {
    pub label: &'static str,
    pub tone: Color32,
    pub level: f32,
    /// Texture pixel height for the 128px-wide augment card dither canvas (2x2 px texels at 1080p).
    pub card_tex_h: usize,
    /// Relative height of the dither glow as a fraction of the inner card width.
    pub card_height_ratio: f32,
    /// Multiplier on the Bayer threshold curve.
    pub gain: f32,
    /// Alpha multiplier for intensity progression from Common to Mythic.
    pub alpha_mul: f32,
}

pub fn tier_visual(tier: Tier) -> TierVisual {
    match tier {
        Tier::SPlus => TierVisual {
            label: "S+",
            tone: Color32::from_rgb(245, 48, 64), // #f53040 Mythic Red
            level: 3.0,
            card_tex_h: 60,
            card_height_ratio: 60.0 / CARD_TEX_W as f32,
            gain: 14.6,
            alpha_mul: 1.24,
        },
        Tier::S => TierVisual {
            label: "S",
            tone: Color32::from_rgb(255, 164, 32), // #ffa420 Legendary Orange
            level: 2.3,
            card_tex_h: 50,
            card_height_ratio: 50.0 / CARD_TEX_W as f32,
            gain: 13.5,
            alpha_mul: 1.14,
        },
        Tier::A => TierVisual {
            label: "A",
            tone: Color32::from_rgb(158, 66, 255), // #9e42ff Epic Purple
            level: 1.7,
            card_tex_h: 42,
            card_height_ratio: 42.0 / CARD_TEX_W as f32,
            gain: 12.6,
            alpha_mul: 1.06,
        },
        Tier::B => TierVisual {
            label: "B",
            tone: Color32::from_rgb(32, 168, 248), // #20a8f8 Rare Blue
            level: 1.1,
            card_tex_h: 35,
            card_height_ratio: 35.0 / CARD_TEX_W as f32,
            gain: 11.6,
            alpha_mul: 0.96,
        },
        Tier::C => TierVisual {
            label: "C",
            tone: Color32::from_rgb(74, 210, 84), // #4ad254 Uncommon Green
            level: 0.6,
            card_tex_h: 27,
            card_height_ratio: 27.0 / CARD_TEX_W as f32,
            gain: 10.8,
            alpha_mul: 0.88,
        },
        Tier::D => TierVisual {
            label: "D",
            tone: Color32::from_rgb(128, 134, 144), // #808690 Common Grey
            level: 0.0,
            card_tex_h: 20,
            card_height_ratio: 20.0 / CARD_TEX_W as f32,
            gain: 9.8,
            alpha_mul: 0.78,
        },
    }
}

#[derive(Default)]
pub struct DitherTextureCache {
    card_textures: HashMap<(Tier, usize), TextureHandle>,
    bench_textures: HashMap<(Tier, usize), TextureHandle>,
}

impl DitherTextureCache {
    /// Releases all cached dither texture handles so egui frees the underlying GPU textures.
    pub fn clear(&mut self) {
        self.card_textures.clear();
        self.bench_textures.clear();
    }

    /// Returns a cached animated frame (`0..DITHER_FRAMES`) of the 128xH Bayer 4x4 card dither,
    /// clipped to the exact stepped bottom contour (outer bevels, shoulders, and center notch).
    pub fn card_texture(
        &mut self,
        ctx: &egui::Context,
        tier: Tier,
        frame: usize,
    ) -> &TextureHandle {
        let frame_idx = frame % DITHER_FRAMES;
        self.card_textures
            .entry((tier, frame_idx))
            .or_insert_with(|| {
                let vis = tier_visual(tier);
                let w = CARD_TEX_W;
                let h = vis.card_tex_h;
                let mut pixels = vec![Color32::TRANSPARENT; w * h];

                let r = vis.tone.r();
                let g = vis.tone.g();
                let b = vis.tone.b();
                let lvl = vis.level;
                let phase = (frame_idx as f32 / DITHER_FRAMES as f32) * TAU;
                let px_w = CARD_WIDTH / w as f32;
                let px_h = CARD_WIDTH * vis.card_height_ratio / h as f32;

                for y in 0..h {
                    let ny = (y as f32 + 0.5) / h as f32;
                    // Test the outer-most bottom edge of each texel against the card trim.
                    let above_bottom = (h - 1 - y) as f32 * px_h;
                    for x in 0..w {
                        let nx = (x as f32 + 0.5) / w as f32;
                        let ax_outer = (nx - 0.5).abs() * CARD_WIDTH + 0.5 * px_w;
                        let clearance = card_interior_clearance(ax_outer, above_bottom);
                        if clearance < 0.0 {
                            continue;
                        }
                        let edge_fade = ((clearance + 1.5) / 4.0).min(1.0);
                        let dx = 2.0 * nx - 1.0;
                        let arch = 1.0 - 0.22 * dx * dx;

                        // Two phase-locked traveling waves animate the upper crest cleanly
                        // so no sparse dots freeze into a static grid at the top.
                        let w1 = (nx * 13.0 + ny * 8.0 + phase).sin();
                        let w2 = (nx * 21.0 - ny * 11.0 - phase * 2.0).sin() * 0.5;
                        let crest_wave = (w1 + w2) * 0.5;
                        let shifted_ny = ((ny - 0.18) / 0.82
                            + crest_wave * 0.12 * (1.0 - ny * 0.5))
                            .clamp(0.0, 1.0);
                        let base_k = shifted_ny.powf(1.65) * arch;
                        let k = (base_k * (1.0 + crest_wave * 0.32)).clamp(0.0, 1.0);
                        let top_fade = ((shifted_ny - 0.10) / 0.20).clamp(0.0, 1.0);

                        let threshold = BAYER4[(x % 4) + (y % 4) * 4] as f32 + 0.95;
                        if k * vis.gain > threshold && top_fade > 0.01 {
                            let base_alpha = ((0.12 + 0.03 * lvl) + (0.28 + 0.06 * lvl) * k)
                                * vis.alpha_mul
                                * top_fade;
                            let a = (base_alpha * edge_fade * 255.0).clamp(0.0, 255.0) as u8;
                            if a > 0 {
                                pixels[y * w + x] = Color32::from_rgba_unmultiplied(r, g, b, a);
                            }
                        }
                    }
                }

                // Crisp rising 2x2 pixel embers/sparks strictly inside the card trim
                let spark_count = (14.0 + lvl * 9.0).round() as u32;
                let tier_seed = (tier as u32 + 1).wrapping_mul(101);
                let frame_t = frame_idx as f32 / DITHER_FRAMES as f32;
                let er = r.saturating_add(55);
                let eg = g.saturating_add(55);
                let eb = b.saturating_add(55);
                let travel_h = h.saturating_sub(3).max(4) as f32;
                for i in 0..spark_count {
                    let s0 = tier_seed + i * 4;
                    let base_x = 6.0 + spark_hash(s0) * (w as f32 - 12.0);
                    let p_off = spark_hash(s0 + 1);
                    let drift = (spark_hash(s0 + 2) - 0.5) * 4.5;
                    let p = (frame_t + p_off).fract();
                    let sy = ((h - 2) as f32 - p * travel_h).floor() as isize;
                    let sx = (base_x + (p * TAU + p_off * 10.0).sin() * drift).round() as isize;
                    if sx < 0 || sx >= w as isize || sy < 0 || sy >= h as isize {
                        continue;
                    }
                    let (ux, uy) = (sx as usize, sy as usize);
                    let nx = (ux as f32 + 0.5) / w as f32;
                    let ax_outer = (nx - 0.5).abs() * CARD_WIDTH + 0.5 * px_w;
                    let above_bottom = (h - 1 - uy) as f32 * px_h;
                    if card_interior_clearance(ax_outer, above_bottom) < 2.0 {
                        continue;
                    }
                    let fade = (p * PI).sin();
                    let a = (fade * (185.0 + lvl * 25.0)).clamp(0.0, 255.0) as u8;
                    if a > pixels[uy * w + ux].a() {
                        pixels[uy * w + ux] = Color32::from_rgba_unmultiplied(er, eg, eb, a);
                    }
                }

                let image = ColorImage::new([w, h], pixels);
                ctx.load_texture(
                    format!("dither_card_{tier:?}_f{frame_idx}"),
                    image,
                    TextureOptions::NEAREST,
                )
            })
    }

    /// Returns a cached animated frame (`0..DITHER_FRAMES`) of the 44x22 Bayer 4x4 bench dither.
    pub fn bench_texture(
        &mut self,
        ctx: &egui::Context,
        tier: Tier,
        frame: usize,
    ) -> &TextureHandle {
        let frame_idx = frame % DITHER_FRAMES;
        self.bench_textures
            .entry((tier, frame_idx))
            .or_insert_with(|| {
                let vis = tier_visual(tier);
                let w = 44usize;
                let h = 22usize;
                let mut pixels = vec![Color32::TRANSPARENT; w * h];

                let r = vis.tone.r();
                let g = vis.tone.g();
                let b = vis.tone.b();
                let lvl = vis.level;
                let phase = (frame_idx as f32 / DITHER_FRAMES as f32) * TAU;
                let wave_amp = 0.10 + lvl * 0.02;

                for y in 0..h {
                    let ny = y as f32 / h as f32;
                    for x in 0..w {
                        let nx = x as f32 / w as f32;
                        let wave = (ny * 4.8 + phase + (nx - 0.5).abs() * 2.6).sin() * wave_amp;
                        let k = (ny.powf(1.42) * (1.0 + wave)).clamp(0.0, 1.0);
                        let threshold = BAYER4[(x % 4) + (y % 4) * 4] as f32 + 0.30;
                        if k * (vis.gain * 0.92) > threshold {
                            let base_alpha = (0.18 + 0.34 * k) * vis.alpha_mul;
                            let a = (base_alpha * 255.0).clamp(0.0, 255.0) as u8;
                            pixels[y * w + x] = Color32::from_rgba_unmultiplied(r, g, b, a);
                        }
                    }
                }

                let image = ColorImage::new([w, h], pixels);
                ctx.load_texture(
                    format!("dither_bench_{tier:?}_f{frame_idx}"),
                    image,
                    TextureOptions::NEAREST,
                )
            })
    }
}
