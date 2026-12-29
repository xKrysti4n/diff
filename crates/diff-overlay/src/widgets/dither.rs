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
use std::f32::consts::TAU;

use diff_types::Tier;
use egui_winit::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};

pub const DITHER_FRAMES: usize = 8;

const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// Visual specification for the 6-tier RPG rarity Bayer 4x4 dithering.
#[derive(Debug, Clone, Copy)]
pub struct TierVisual {
    pub label: &'static str,
    pub tone: Color32,
    pub level: f32,
    /// Texture pixel height for the 88px-wide augment card dither canvas.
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
            card_tex_h: 52,
            card_height_ratio: 0.47,
            gain: 14.6,
            alpha_mul: 1.24,
        },
        Tier::S => TierVisual {
            label: "S",
            tone: Color32::from_rgb(255, 164, 32), // #ffa420 Legendary Orange
            level: 2.3,
            card_tex_h: 43,
            card_height_ratio: 0.39,
            gain: 13.5,
            alpha_mul: 1.14,
        },
        Tier::A => TierVisual {
            label: "A",
            tone: Color32::from_rgb(158, 66, 255), // #9e42ff Epic Purple
            level: 1.7,
            card_tex_h: 36,
            card_height_ratio: 0.33,
            gain: 12.6,
            alpha_mul: 1.06,
        },
        Tier::B => TierVisual {
            label: "B",
            tone: Color32::from_rgb(32, 168, 248), // #20a8f8 Rare Blue
            level: 1.1,
            card_tex_h: 29,
            card_height_ratio: 0.27,
            gain: 11.6,
            alpha_mul: 0.96,
        },
        Tier::C => TierVisual {
            label: "C",
            tone: Color32::from_rgb(74, 210, 84), // #4ad254 Uncommon Green
            level: 0.6,
            card_tex_h: 23,
            card_height_ratio: 0.21,
            gain: 10.8,
            alpha_mul: 0.88,
        },
        Tier::D => TierVisual {
            label: "D",
            tone: Color32::from_rgb(128, 134, 144), // #808690 Common Grey
            level: 0.0,
            card_tex_h: 18,
            card_height_ratio: 0.16,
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

    /// Returns a cached animated frame (`0..DITHER_FRAMES`) of the 88xH Bayer 4x4 card dither,
    /// clipped to the card's chamfered bottom corners with an upward-drifting shimmer wave.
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
                let w = 88usize;
                let h = vis.card_tex_h;
                let mut pixels = vec![Color32::TRANSPARENT; w * h];

                let r = vis.tone.r();
                let g = vis.tone.g();
                let b = vis.tone.b();
                let lvl = vis.level;
                let phase = (frame_idx as f32 / DITHER_FRAMES as f32) * TAU;
                let wave_amp = 0.11 + lvl * 0.025;

                for y in 0..h {
                    let ny = y as f32 / h as f32;
                    // Chamfered bottom corner mask matching LoL's inner card frame
                    let chamfer_inset = if ny > 0.61 {
                        ((ny - 0.61) / 0.39) * 0.12
                    } else {
                        0.0
                    };

                    for x in 0..w {
                        let nx = x as f32 / w as f32;
                        if nx < chamfer_inset || nx > (1.0 - chamfer_inset) {
                            continue;
                        }

                        // Horizontal side fade mask: transparent -> 1.0 at 15%..85% -> transparent
                        let side_fade = if nx < 0.15 {
                            nx / 0.15
                        } else if nx > 0.85 {
                            (1.0 - nx) / 0.15
                        } else {
                            1.0
                        };

                        let dx = (x as f32 - 44.0) / 45.0;
                        let arch = (1.0 - dx * dx).max(0.0);
                        let base_k = ny.powf(1.48) * arch;

                        // Upward-drifting shimmer wave modulating the Bayer threshold
                        let wave = (ny * 5.2 + phase + (nx - 0.5).abs() * 3.2).sin() * wave_amp;
                        let k = (base_k * (1.0 + wave)).clamp(0.0, 1.0);

                        let threshold = BAYER4[(x % 4) + (y % 4) * 4] as f32 + 0.30;
                        if k * vis.gain > threshold {
                            let base_alpha =
                                ((0.12 + 0.03 * lvl) + (0.28 + 0.06 * lvl) * k) * vis.alpha_mul;
                            let a = (base_alpha * side_fade * 255.0).clamp(0.0, 255.0) as u8;
                            pixels[y * w + x] = Color32::from_rgba_unmultiplied(r, g, b, a);
                        }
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
