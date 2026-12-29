//! Runeterra regional palettes, champion-to-region mapping, Bayer 4x4 hero splash dithering,
//! and procedural Bayer 4x4 regional widescreen landscapes (168x540 upscaled 2x nearest-neighbor).

use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage, imageops::FilterType};
use smallvec::SmallVec;

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuneterraRegion {
    Ionia,
    Zaun,
    Piltover,
    Shurima,
    Freljord,
    Noxus,
    Demacia,
    Bilgewater,
    Targon,
    ShadowIsles,
    Ixtal,
    TheVoid,
    BandleCity,
}

impl RuneterraRegion {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ionia => "Ionia",
            Self::Zaun => "Zaun",
            Self::Piltover => "Piltover",
            Self::Shurima => "Shurima",
            Self::Freljord => "Freljord",
            Self::Noxus => "Noxus",
            Self::Demacia => "Demacia",
            Self::Bilgewater => "Bilgewater",
            Self::Targon => "Targon",
            Self::ShadowIsles => "Shadow Isles",
            Self::Ixtal => "Ixtal",
            Self::TheVoid => "The Void",
            Self::BandleCity => "Bandle City",
        }
    }

    pub fn accent_hex(self) -> u32 {
        match self {
            Self::Ionia => 0xb99aff,
            Self::Zaun => 0x67dbc4,
            Self::Piltover => 0xefc27e,
            Self::Shurima => 0xfb8094,
            Self::Freljord => 0x77e2ff,
            Self::Noxus => 0xff7765,
            Self::Demacia => 0xffdb83,
            Self::Bilgewater => 0xffae60,
            Self::Targon => 0xd4b8ff,
            Self::ShadowIsles => 0x57e9bd,
            Self::Ixtal => 0xacf085,
            Self::TheVoid => 0xf18eff,
            Self::BandleCity => 0xffce6a,
        }
    }

    pub fn ramp(self) -> [[u8; 3]; 13] {
        match self {
            Self::Ionia => hex_ramp([
                0x09090b, 0x151321, 0x262044, 0x3a3062, 0x514384, 0x6b56b8, 0x8168d6, 0x9c82e8,
                0xb59bf7, 0xcdb8ff, 0xe9cbff, 0xf1e5ff, 0xf8f4ff,
            ]),
            Self::Zaun => hex_ramp([
                0x09090b, 0x0f1221, 0x102235, 0x0d3843, 0x124855, 0x215966, 0x327980, 0x419c98,
                0x5fc8b2, 0x94d4be, 0xc2f4d8, 0xe2f9de, 0xfff9ee,
            ]),
            Self::Piltover => hex_ramp([
                0x09090b, 0x111925, 0x172737, 0x233e54, 0x355a6d, 0x4b7884, 0x6c948f, 0xa8a484,
                0xc9af79, 0xecc782, 0xffda93, 0xffebb2, 0xfff9e4,
            ]),
            Self::Shurima => hex_ramp([
                0x09090b, 0x201319, 0x371c29, 0x582533, 0x793040, 0xa4364a, 0xc64a58, 0xe76464,
                0xfb876f, 0xffaa85, 0xffcba4, 0xffe4c0, 0xfff3dd,
            ]),
            Self::Freljord => hex_ramp([
                0x09090b, 0x0b121f, 0x0e1c33, 0x102548, 0x122e5c, 0x153870, 0x174184, 0x2f69a3,
                0x4792c2, 0x5fbae0, 0x77e2ff, 0xbbedf5, 0xfff7ea,
            ]),
            Self::Noxus => hex_ramp([
                0x09090b, 0x1e0b0f, 0x320d13, 0x470f17, 0x5c101a, 0x70121e, 0x851422, 0xa42d33,
                0xc24644, 0xe15e54, 0xff7765, 0xffb7a8, 0xfff7ea,
            ]),
            Self::Demacia => hex_ramp([
                0x09090b, 0x101826, 0x172641, 0x1e355d, 0x244378, 0x2b5293, 0x3260ae, 0x657fa3,
                0x999e99, 0xccbc8e, 0xffdb83, 0xffe9b7, 0xfff7ea,
            ]),
            Self::Bilgewater => hex_ramp([
                0x09090b, 0x201110, 0x361915, 0x4d211a, 0x64291e, 0x7a3123, 0x913928, 0xad5636,
                0xc87444, 0xe49152, 0xffae60, 0xffd3a5, 0xfff7ea,
            ]),
            Self::Targon => hex_ramp([
                0x09090b, 0x15162b, 0x22224c, 0x2e2f6c, 0x3a3c8c, 0x4748ad, 0x5355cd, 0x736eda,
                0x9487e6, 0xb49ff3, 0xd4b8ff, 0xead8f5, 0xfff7ea,
            ]),
            Self::ShadowIsles => hex_ramp([
                0x09090b, 0x0b1918, 0x0d2825, 0x0f3832, 0x11473e, 0x13574b, 0x156658, 0x268771,
                0x36a88b, 0x47c8a4, 0x57e9bd, 0xabf0d4, 0xfff7ea,
            ]),
            Self::Ixtal => hex_ramp([
                0x09090b, 0x0a1b15, 0x0a2d1f, 0x0b4029, 0x0b5232, 0x0c643c, 0x0c7646, 0x349556,
                0x5cb366, 0x84d275, 0xacf085, 0xd6f4b8, 0xfff7ea,
            ]),
            Self::TheVoid => hex_ramp([
                0x09090b, 0x1b0d24, 0x2e113d, 0x401556, 0x52186f, 0x651c88, 0x7720a1, 0x963cb9,
                0xb457d0, 0xd373e8, 0xf18eff, 0xf8c3f5, 0xfff7ea,
            ]),
            Self::BandleCity => hex_ramp([
                0x09090b, 0x161c14, 0x232f1e, 0x304227, 0x3d5530, 0x4a683a, 0x577b43, 0x81904d,
                0xaba557, 0xd5b960, 0xffce6a, 0xffe3aa, 0xfff7ea,
            ]),
        }
    }
}

const fn hex_ramp(hexes: [u32; 13]) -> [[u8; 3]; 13] {
    let mut out = [[0u8; 3]; 13];
    let mut i = 0;
    while i < 13 {
        let h = hexes[i];
        out[i] = [
            ((h >> 16) & 0xff) as u8,
            ((h >> 8) & 0xff) as u8,
            (h & 0xff) as u8,
        ];
        i += 1;
    }
    out
}

#[derive(Debug, Clone, Copy)]
pub struct RegionProfile {
    pub region: RuneterraRegion,
    pub accent_hex: u32,
    pub cross: [f32; 2],
}

pub fn champion_region_profile(champion_key: Option<&str>, tags: &[String]) -> RegionProfile {
    let region = match champion_key {
        Some(
            "Ahri" | "Akali" | "Hwei" | "Irelia" | "Ivern" | "Jhin" | "Karma" | "Kayn" | "Kennen"
            | "LeeSin" | "Lillia" | "MasterYi" | "MonkeyKing" | "Rakan" | "Sett" | "Shen"
            | "Syndra" | "Varus" | "Xayah" | "Yasuo" | "Yone" | "Zed",
        ) => RuneterraRegion::Ionia,
        Some(
            "Blitzcrank" | "DrMundo" | "Ekko" | "Janna" | "Jinx" | "Renata" | "Singed" | "Twitch"
            | "Urgot" | "Viktor" | "Warwick" | "Zac" | "Zeri" | "Ziggs",
        ) => RuneterraRegion::Zaun,
        Some(
            "Caitlyn" | "Camille" | "Corki" | "Ezreal" | "Heimerdinger" | "Jayce" | "Orianna"
            | "Seraphine" | "Vi",
        ) => RuneterraRegion::Piltover,
        Some(
            "Aatrox" | "Akshan" | "Amumu" | "Azir" | "KSante" | "Naafiri" | "Nasus" | "Rammus"
            | "Renekton" | "Sivir" | "Skarner" | "Taliyah" | "Xerath",
        ) => RuneterraRegion::Shurima,
        Some(
            "Anivia" | "Ashe" | "Aurora" | "Braum" | "Gnar" | "Gragas" | "Lissandra" | "Nunu"
            | "Olaf" | "Ornn" | "Sejuani" | "Trundle" | "Tryndamere" | "Udyr" | "Volibear",
        ) => RuneterraRegion::Freljord,
        Some(
            "Ambessa" | "Annie" | "Briar" | "Cassiopeia" | "Darius" | "Draven" | "Katarina"
            | "Kled" | "Leblanc" | "Mel" | "Mordekaiser" | "Rell" | "Riven" | "Samira" | "Sion"
            | "Swain" | "Talon" | "Vladimir",
        ) => RuneterraRegion::Noxus,
        Some(
            "Fiora" | "Galio" | "Garen" | "JarvanIV" | "Kayle" | "Lucian" | "Lux" | "Morgana"
            | "Poppy" | "Quinn" | "Shyvana" | "Sona" | "Sylas" | "Vayne" | "XinZhao",
        ) => RuneterraRegion::Demacia,
        Some(
            "Fizz" | "Gangplank" | "Graves" | "Illaoi" | "MissFortune" | "Nautilus" | "Nilah"
            | "Pyke" | "TahmKench" | "TwistedFate",
        ) => RuneterraRegion::Bilgewater,
        Some(
            "Aphelios" | "AurelionSol" | "Bard" | "Diana" | "Leona" | "Nami" | "Pantheon"
            | "Soraka" | "Taric" | "Zoe",
        ) => RuneterraRegion::Targon,
        Some(
            "Elise" | "Evelynn" | "Fiddlesticks" | "Gwen" | "Hecarim" | "Kalista" | "Karthus"
            | "Kindred" | "Maokai" | "Nocturne" | "Senna" | "Shaco" | "Thresh" | "Vex" | "Viego"
            | "Yorick",
        ) => RuneterraRegion::ShadowIsles,
        Some("Malphite" | "Milio" | "Neeko" | "Nidalee" | "Qiyana" | "Rengar" | "Zyra") => {
            RuneterraRegion::Ixtal
        }
        Some(
            "Belveth" | "Chogath" | "Kaisa" | "Kassadin" | "Khazix" | "KogMaw" | "Malzahar"
            | "RekSai" | "Velkoz",
        ) => RuneterraRegion::TheVoid,
        Some("Lulu" | "Rumble" | "Smolder" | "Teemo" | "Tristana" | "Veigar" | "Yuumi") => {
            RuneterraRegion::BandleCity
        }
        _ => match tags.first().map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("tank") => RuneterraRegion::Freljord,
            Some("fighter") => RuneterraRegion::Noxus,
            Some("marksman") => RuneterraRegion::Piltover,
            Some("assassin") => RuneterraRegion::ShadowIsles,
            Some("support") => RuneterraRegion::Targon,
            _ => RuneterraRegion::Ionia,
        },
    };

    let cross = match champion_key {
        Some("Ahri") => [0.594, 0.238],
        Some("Jinx") => [0.643, 0.219],
        Some("Caitlyn") => [0.737, 0.21],
        Some("Aatrox") => [0.67, 0.31],
        Some("Ashe") => [0.662, 0.251],
        Some("Darius") => [0.539, 0.152],
        Some("Lux") => [0.601, 0.27],
        Some("MissFortune") => [0.727, 0.335],
        Some("Diana") => [0.681, 0.346],
        Some("Yorick") => [0.642, 0.176],
        Some("Qiyana") => [0.516, 0.249],
        Some("Velkoz") => [0.577, 0.431],
        Some("Teemo") => [0.522, 0.289],
        _ => [0.64, 0.25],
    };

    RegionProfile {
        region,
        accent_hex: region.accent_hex(),
        cross,
    }
}

/// Applies ordered Bayer 4x4 dithering (matching `drawHeroSplash` in `championRegions.ts`)
/// to a decoded champion splash image, returning a crisp 2x nearest-neighbor BGRA `RgbaImage`
/// sized `760x220` (cell grid `380x110`) with smooth obsidian edge fade baked into alpha.
pub fn dither_hero_splash_bgra(
    source: &RgbaImage,
    region: RuneterraRegion,
    cross: [f32; 2],
    champion_key: Option<&str>,
) -> RgbaImage {
    let w = 380u32;
    let h = 110u32;
    let pal = region.ramp();

    let (sw, sh) = source.dimensions();
    let iw = ((w as f32) * 1.14).max(
        (h as f32)
            * if champion_key == Some("Aatrox") {
                4.1
            } else {
                3.72
            },
    );
    let ih = iw * (sh as f32) / (sw.max(1) as f32);
    let fx = (w as f32) * 0.665;
    let fy = (h as f32) * 0.405;
    let ox = fx - iw * cross[0];
    let oy = fy - ih * cross[1];

    // Pre-resize source smoothly once to target draw box
    let scaled_w = (iw.round() as u32).max(1);
    let scaled_h = (ih.round() as u32).max(1);
    let scaled = image::imageops::resize(source, scaled_w, scaled_h, FilterType::Triangle);

    let mut out = RgbaImage::new(w * 2, h * 2);
    let ox_i = ox.round() as i32;
    let oy_i = oy.round() as i32;

    for y in 0..h {
        for x in 0..w {
            let sx = x as i32 - ox_i;
            let sy = y as i32 - oy_i;
            let [sr, sg, sb] =
                if sx >= 0 && sy >= 0 && (sx as u32) < scaled_w && (sy as u32) < scaled_h {
                    let p = scaled.get_pixel(sx as u32, sy as u32).0;
                    [p[0] as f32, p[1] as f32, p[2] as f32]
                } else {
                    [9.0, 9.0, 11.0]
                };

            let d = (BAYER[((y % 4) * 4 + (x % 4)) as usize] as f32 + 0.5) / 16.0;
            let mut l = (sr * 0.32 + sg * 0.50 + sb * 0.18) / 255.0;
            l = ((l - 0.045) * 1.13).clamp(0.0, 1.0);

            let fx_n = x as f32 / w as f32;
            let fy_n = y as f32 / h as f32;
            let edge = ((fx_n - 0.02) / 0.50).clamp(0.0, 1.0)
                * ((1.0 - fy_n) * 5.0).clamp(0.0, 1.0)
                * ((1.0 - fx_n) * 9.0).clamp(0.0, 1.0);

            let tone_val = (l.powf(0.82) * edge).clamp(0.0, 1.0);
            let z = (tone_val * 11.4 + (d - 0.5) * (2.2 + 1.6 * (1.0 - tone_val)) + 0.4)
                .floor()
                .clamp(0.0, 12.0) as usize;
            let pc = pal[z];

            let mix_ch = |src: f32, pal_v: u8| -> u8 {
                let q = (((src * 1.09 + (d - 0.5) * 23.0) / 17.0).round() * 17.0).clamp(0.0, 255.0);
                let t = 0.53 * edge;
                (pal_v as f32 + (q - pal_v as f32) * t)
                    .clamp(0.0, 255.0)
                    .round() as u8
            };

            let r = mix_ch(sr, pc[0]);
            let g = mix_ch(sg, pc[1]);
            let b = mix_ch(sb, pc[2]);
            let alpha = (edge.powf(0.65) * 245.0).clamp(0.0, 255.0).round() as u8;
            let bgra = Rgba([b, g, r, alpha]);

            let bx = x * 2;
            let by = y * 2;
            out.put_pixel(bx, by, bgra);
            out.put_pixel(bx + 1, by, bgra);
            out.put_pixel(bx, by + 1, bgra);
            out.put_pixel(bx + 1, by + 1, bgra);
        }
    }

    out
}

/// Renders a procedural 168x540 (upscaled 2x nearest-neighbor to 336x1080 BGRA) Bayer-dithered
/// landscape in the exact 13-stop color ramp of any of the 13 Runeterra regions.
pub fn render_region_valley_bgra(region: RuneterraRegion, east: bool) -> RgbaImage {
    let w = 168usize;
    let h = 540usize;
    let pal = region.ramp();
    let region_salt = (region as usize as i64 + 1) * 19937;
    let mut seed: i64 = (if east { 734 } else { 5255 }) + region_salt;
    let mut rand = || -> f64 {
        seed = (seed * 16807) % 2_147_483_647;
        seed as f64 / 2_147_483_647.0
    };

    let mut field = vec![0.0f32; w * h];
    let set = |f: &mut [f32], x: i32, y: i32, v: f64| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            f[y as usize * w + x as usize] = v as f32;
        }
    };
    let add_glow = |f: &mut [f32], cx: i32, cy: i32, r: i32, power: f64| {
        let rf = r as f64;
        for dy in -r..=r {
            for dx in -r..=r {
                let d = ((dx * dx + dy * dy) as f64).sqrt() / rf;
                let x = cx + dx;
                let y = cy + dy;
                if d < 1.0 && x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    f[y as usize * w + x as usize] += (power * (1.0 - d).powi(2)) as f32;
                }
            }
        }
    };

    // Sky gradient + atmospheric celestial glow tuned per region
    let (orb_x, orb_y, orb_r) = match region {
        RuneterraRegion::Shurima | RuneterraRegion::Demacia => {
            (if east { 96 } else { 72 }, 132, 22)
        }
        RuneterraRegion::Targon | RuneterraRegion::TheVoid => (if east { 88 } else { 80 }, 118, 28),
        RuneterraRegion::Freljord | RuneterraRegion::ShadowIsles => {
            (if east { 104 } else { 64 }, 144, 18)
        }
        _ => (if east { 92 } else { 76 }, 148, 16),
    };

    for y in 0..h {
        let yf = (y as f64 / 220.0).clamp(0.0, 1.0);
        for x in 0..w {
            let wave = (y as f64 * 0.025 + x as f64 * 0.014 + region_salt as f64 * 0.001).cos();
            let sky = 1.2 + 5.2 * yf + 0.45 * wave;
            field[y * w + x] = sky as f32;
        }
    }
    add_glow(&mut field, orb_x, orb_y, orb_r * 4, 3.2);

    // Celestial disc / rift beacon
    for dy in -orb_r..=orb_r {
        for dx in -orb_r..=orb_r {
            let dist = ((dx * dx + dy * dy) as f64).sqrt();
            if dist < orb_r as f64 {
                let v = if dist > orb_r as f64 * 0.85 {
                    9.8
                } else {
                    11.8 - (dy as f64 * 0.06)
                };
                set(&mut field, orb_x + dx, orb_y + dy, v);
            }
        }
    }

    // Stars / floating embers / spores
    for i in 0..160 {
        let x = (rand() * w as f64) as i32;
        let y = (rand() * 190.0) as i32;
        let b = 6.2 + rand() * 4.5;
        set(&mut field, x, y, b);
        if i % 24 == 0 {
            add_glow(&mut field, x, y, 5, 2.0);
        }
    }

    // Layered mountain ridges with deterministic wobble
    let ridge_layers: [(f64, f64, f64, f64); 4] = [
        (165.0, 4.4, 1.4, 3.5),
        (225.0, 3.2, 1.5, 4.2),
        (305.0, 2.0, 1.3, 4.8),
        (395.0, 0.9, 0.8, 5.2),
    ];
    for (layer_idx, &(base_y, tone, haze, amp)) in ridge_layers.iter().enumerate() {
        let freq1 = 0.028 + layer_idx as f64 * 0.011;
        let freq2 = 0.071 + layer_idx as f64 * 0.017;
        let phase = (region as usize as f64) * 1.37 + if east { 2.1 } else { 0.4 };
        let mut wobble = 0.0;
        for x in 0..w {
            wobble = wobble * 0.72 + (rand() - 0.5) * amp;
            let slope = if east {
                (w - x) as f64 * 0.14
            } else {
                x as f64 * 0.14
            };
            let crest = (base_y
                + slope
                + (x as f64 * freq1 + phase).sin() * 24.0
                + (x as f64 * freq2 - phase * 0.7).cos() * 11.0
                + wobble)
                .round() as i32;
            for y in crest.max(0)..(h as i32) {
                let frac = ((y - crest) as f64 / 42.0).min(1.0);
                set(&mut field, x as i32, y, tone + haze * frac);
            }
            // Rim highlight on top edge
            set(&mut field, x as i32, crest, tone + 1.35);
            // Architectural spires / monoliths on middle ridge
            if layer_idx == 1 && (x % 23 == 7) && rand() > 0.35 {
                let sh = 26 + (rand() * 34.0) as i32;
                let half = 2 + (rand() * 3.0) as i32;
                for sy in (crest - sh)..=crest {
                    let narrow = ((crest - sy) as f64 / sh as f64) * half as f64;
                    let hw = (half as f64 - narrow * 0.7).max(1.0) as i32;
                    for sx in -hw..=hw {
                        set(&mut field, x as i32 + sx, sy, 1.5);
                    }
                    set(&mut field, x as i32 - hw, sy, 3.4);
                }
                // Lit beacon tip
                add_glow(&mut field, x as i32, crest - sh, 8, 2.8);
                set(&mut field, x as i32, crest - sh, 11.2);
            }
        }
    }

    // Water / mist shimmer band near bottom
    for _ in 0..95 {
        let x = (rand() * (w - 16) as f64) as i32 + 4;
        let y = 360 + (rand() * 120.0) as i32;
        let rw = 2 + (rand() * 11.0) as i32;
        let v = 4.2 + rand() * 3.8;
        for dx in 0..rw {
            set(&mut field, x + dx, y, v);
        }
    }

    // Bayer 4x4 quantize + 2x nearest-neighbor upscale + inner edge alpha fade
    let mut out = RgbaImage::new((w * 2) as u32, (h * 2) as u32);
    for y in 0..h {
        for x in 0..w {
            let inner = if east { x } else { w - 1 - x } as f64;
            let falloff = (inner / 76.0).clamp(0.0, 1.0);
            let blend = falloff * falloff * (3.0 - 2.0 * falloff);
            let base = ((h - y) as f64 / 72.0).clamp(0.0, 1.0);
            let top = (y as f64 / 52.0).clamp(0.0, 1.0);
            let v = field[y * w + x] as f64 * base * blend * (0.84 + 0.16 * top);
            let threshold = (BAYER[(x % 4) + (y % 4) * 4] as f64 + 0.5) / 16.0;
            let idx = (v + threshold).floor().clamp(0.0, 12.0) as usize;
            let [r, g, b] = pal[idx];

            let inner_frac = inner / (w as f64);
            let alpha_f = (inner_frac / 0.38).clamp(0.0, 1.0) * 0.92;
            let bgra = Rgba([b, g, r, (alpha_f * 255.0).round() as u8]);
            let bx = (x * 2) as u32;
            let by = (y * 2) as u32;
            out.put_pixel(bx, by, bgra);
            out.put_pixel(bx + 1, by, bgra);
            out.put_pixel(bx, by + 1, bgra);
            out.put_pixel(bx + 1, by + 1, bgra);
        }
    }
    out
}

pub fn build_region_valley_image(region: RuneterraRegion, east: bool) -> Arc<RenderImage> {
    let img = render_region_valley_bgra(region, east);
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}
