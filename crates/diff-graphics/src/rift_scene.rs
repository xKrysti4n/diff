//! 1:1 Rust port of `apps/diff-app/src/features/tierlist/riftScene.ts`.
//!
//! Renders the reactive local-time Bayer-dithered pixel-art Rift panorama (448x72, upscaled 2x
//! nearest-neighbor to 896x144 with smooth left/bottom alpha fade) and widescreen side valleys
//! (168x540, shown at viewport widths >= 1400px with inner edge alpha fade).

use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, Rgba, RgbaImage};
use smallvec::SmallVec;

#[derive(Debug, Clone)]
pub struct Atmosphere {
    pub colors: [[u8; 3]; 13],
    pub sun: bool,
    pub mx: i32,
    pub my: i32,
    pub stars: f64,
    pub hour: f64,
    pub daylight: f64,
}

#[inline]
fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    x.clamp(lo, hi)
}

#[inline]
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

const RAMP_NIGHT: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x0e, 0x14, 0x22],
    [0x16, 0x24, 0x3b],
    [0x1d, 0x31, 0x52],
    [0x27, 0x43, 0x6f],
    [0x33, 0x57, 0x90],
    [0x41, 0x6d, 0xb0],
    [0x57, 0x89, 0xd1],
    [0x74, 0xa3, 0xe4],
    [0x93, 0xbe, 0xf5],
    [0xb6, 0xd4, 0xff],
    [0xd2, 0xe7, 0xff],
    [0xeb, 0xf6, 0xff],
];

const RAMP_BLUE: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x12, 0x13, 0x26],
    [0x24, 0x20, 0x41],
    [0x35, 0x2a, 0x57],
    [0x49, 0x34, 0x6a],
    [0x61, 0x41, 0x7c],
    [0x86, 0x55, 0x83],
    [0xb6, 0x69, 0x8c],
    [0xd6, 0x83, 0x93],
    [0xf7, 0xac, 0x99],
    [0xff, 0xd2, 0x9c],
    [0xff, 0xdf, 0xb5],
    [0xff, 0xf0, 0xdb],
];

const RAMP_DAWN: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x16, 0x17, 0x2a],
    [0x31, 0x27, 0x45],
    [0x4f, 0x35, 0x59],
    [0x71, 0x45, 0x6a],
    [0x98, 0x5d, 0x78],
    [0xc9, 0x77, 0x81],
    [0xf0, 0x92, 0x88],
    [0xff, 0xb3, 0x8a],
    [0xff, 0xd4, 0x94],
    [0xff, 0xdb, 0x9a],
    [0xff, 0xec, 0xb2],
    [0xff, 0xf9, 0xdf],
];

const RAMP_MORNING: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x11, 0x20, 0x30],
    [0x1c, 0x35, 0x47],
    [0x2d, 0x53, 0x66],
    [0x43, 0x78, 0x88],
    [0x6d, 0x99, 0xa3],
    [0x8b, 0xb4, 0xbb],
    [0xb1, 0xd0, 0xcc],
    [0xf5, 0xd6, 0xa0],
    [0xff, 0xe6, 0xac],
    [0xff, 0xf2, 0xbe],
    [0xff, 0xfa, 0xd5],
    [0xff, 0xff, 0xf0],
];

const RAMP_DAY: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x0f, 0x1b, 0x22],
    [0x12, 0x33, 0x3c],
    [0x19, 0x49, 0x56],
    [0x24, 0x67, 0x7b],
    [0x36, 0x89, 0xad],
    [0x4e, 0xaa, 0xde],
    [0x78, 0xc4, 0xec],
    [0xa6, 0xde, 0xf8],
    [0xe2, 0xf4, 0xff],
    [0xff, 0xd1, 0x6b],
    [0xff, 0xe7, 0x99],
    [0xff, 0xfb, 0xdb],
];

const RAMP_LATE: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x10, 0x1e, 0x2b],
    [0x20, 0x2e, 0x44],
    [0x34, 0x49, 0x64],
    [0x4b, 0x68, 0x84],
    [0x6d, 0x88, 0xa1],
    [0x9b, 0xa2, 0x9f],
    [0xca, 0xc3, 0x96],
    [0xff, 0xd0, 0x85],
    [0xff, 0xe2, 0xa1],
    [0xff, 0xcb, 0x56],
    [0xff, 0xe8, 0x87],
    [0xff, 0xfa, 0xd2],
];

const RAMP_SUNSET: [[u8; 3]; 13] = [
    [0x09, 0x09, 0x0b],
    [0x21, 0x17, 0x29],
    [0x3d, 0x26, 0x3e],
    [0x62, 0x33, 0x4a],
    [0x8d, 0x42, 0x51],
    [0xbe, 0x54, 0x51],
    [0xe8, 0x71, 0x4d],
    [0xfa, 0x90, 0x44],
    [0xfd, 0xb8, 0x56],
    [0xff, 0xd0, 0x74],
    [0xff, 0xd3, 0x68],
    [0xff, 0xe1, 0x8d],
    [0xff, 0xf4, 0xca],
];

#[derive(Clone, Copy)]
enum Swatch {
    Night,
    Blue,
    Dawn,
    Morning,
    Day,
    Late,
    Sunset,
}

fn swatch_ramp(s: Swatch) -> &'static [[u8; 3]; 13] {
    match s {
        Swatch::Night => &RAMP_NIGHT,
        Swatch::Blue => &RAMP_BLUE,
        Swatch::Dawn => &RAMP_DAWN,
        Swatch::Morning => &RAMP_MORNING,
        Swatch::Day => &RAMP_DAY,
        Swatch::Late => &RAMP_LATE,
        Swatch::Sunset => &RAMP_SUNSET,
    }
}

const CYCLE: &[(f64, Swatch, f64)] = &[
    (0.0, Swatch::Night, 1.0),
    (4.75, Swatch::Night, 1.0),
    (5.6, Swatch::Blue, 0.35),
    (6.5, Swatch::Dawn, 0.05),
    (8.0, Swatch::Morning, 0.0),
    (10.5, Swatch::Day, 0.0),
    (15.8, Swatch::Day, 0.0),
    (17.7, Swatch::Late, 0.0),
    (19.0, Swatch::Sunset, 0.0),
    (19.65, Swatch::Sunset, 0.08),
    (20.35, Swatch::Blue, 0.38),
    (21.5, Swatch::Night, 1.0),
    (24.0, Swatch::Night, 1.0),
];

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

pub fn atmosphere(raw_hour: f64) -> Atmosphere {
    let hour = ((raw_hour % 24.0) + 24.0) % 24.0;
    let idx = CYCLE
        .iter()
        .position(|s| s.0 > hour)
        .unwrap_or(CYCLE.len() - 1)
        .max(1);
    let (a, sa, n1) = CYCLE[idx - 1];
    let (b, sb, n2) = CYCLE[idx];
    let u = (hour - a) / (b - a);
    let f = u * u * (3.0 - 2.0 * u);

    let ra = swatch_ramp(sa);
    let rb = swatch_ramp(sb);
    let mut colors = [[0u8; 3]; 13];
    for i in 0..13 {
        colors[i] = [
            mix(ra[i][0] as f64, rb[i][0] as f64, f).round() as u8,
            mix(ra[i][1] as f64, rb[i][1] as f64, f).round() as u8,
            mix(ra[i][2] as f64, rb[i][2] as f64, f).round() as u8,
        ];
    }

    let sun = (5.6..20.35).contains(&hour);
    let p = if sun {
        (hour - 5.6) / 14.75
    } else {
        ((hour + 3.65) % 24.0) / 9.25
    };
    let elevation = (p * std::f64::consts::PI).sin().max(0.0);
    let mx = if sun {
        293.0 + 34.0 * p
    } else {
        293.0 + 49.0 * p
    }
    .round() as i32;
    let my = if sun {
        56.0 - 32.0 * elevation.powf(0.38)
    } else {
        56.0 - 30.0 * elevation.powf(0.33)
    }
    .round() as i32;

    Atmosphere {
        colors,
        sun,
        mx,
        my,
        stars: mix(n1, n2, f),
        hour,
        daylight: if sun {
            clamp(elevation * 3.0, 0.0, 1.0)
        } else {
            0.0
        },
    }
}

/// Returns local wall-clock `(hour_float, ms_until_next_minute)`.
/// Honors optional `DIFF_SCENE_HOUR` environment variable for deterministic visual comparison.
pub fn current_local_hour_and_next_tick_ms() -> (f64, u64) {
    if let Ok(raw) = std::env::var("DIFF_SCENE_HOUR")
        && let Ok(h) = raw.trim().parse::<f64>()
    {
        return (((h % 24.0) + 24.0) % 24.0, 60_000);
    }

    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            w_year: u16,
            w_month: u16,
            w_day_of_week: u16,
            w_day: u16,
            w_hour: u16,
            w_minute: u16,
            w_second: u16,
            w_milliseconds: u16,
        }
        unsafe extern "system" {
            fn GetLocalTime(lp_system_time: *mut SystemTime);
        }
        let mut st = SystemTime {
            w_year: 0,
            w_month: 0,
            w_day_of_week: 0,
            w_day: 0,
            w_hour: 0,
            w_minute: 0,
            w_second: 0,
            w_milliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        let hour = st.w_hour as f64 + st.w_minute as f64 / 60.0;
        let elapsed_ms = st.w_second as u64 * 1000 + st.w_milliseconds as u64;
        let delay = 60_026u64.saturating_sub(elapsed_ms).max(1_000);
        (hour, delay)
    }

    #[cfg(not(windows))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let day_secs = secs % 86400;
        let hour = (day_secs as f64) / 3600.0;
        let delay = (60 - (day_secs % 60)) * 1000 + 26;
        (hour, delay)
    }
}

struct Atlas {
    w: usize,
    h: usize,
    seed: i64,
    points: Vec<f32>,
}

impl Atlas {
    fn new(w: usize, h: usize, initial_seed: i64) -> Self {
        Self {
            w,
            h,
            seed: initial_seed,
            points: vec![0.0; w * h],
        }
    }

    fn set_seed(&mut self, s: i64) {
        self.seed = s;
    }

    #[inline]
    fn random(&mut self) -> f64 {
        self.seed = (self.seed * 16807) % 2_147_483_647;
        (self.seed as f64) / 2_147_483_647.0
    }

    #[inline]
    fn roll(&mut self, n: i32) -> i32 {
        (self.random() * n as f64).floor() as i32
    }

    #[inline]
    fn set(&mut self, x: f64, y: f64, n: f64) {
        let ix = x.floor() as isize;
        let iy = y.floor() as isize;
        if ix >= 0 && iy >= 0 && (ix as usize) < self.w && (iy as usize) < self.h {
            self.points[iy as usize * self.w + ix as usize] = n as f32;
        }
    }

    #[inline]
    fn field(&self, x: f64, y: f64) -> f64 {
        let ix = clamp(x.round(), 0.0, (self.w - 1) as f64) as usize;
        let iy = clamp(y.round(), 0.0, (self.h - 1) as f64) as usize;
        self.points[iy * self.w + ix] as f64
    }

    #[inline]
    fn add(&mut self, x: f64, y: f64, v: f64) {
        let cur = self.field(x, y);
        self.set(x, y, cur + v);
    }

    fn rect(&mut self, x: f64, y: f64, a: f64, b: f64, n: f64) {
        let mut i = x;
        while i < x + a {
            let mut j = y;
            while j < y + b {
                self.set(i, j, n);
                j += 1.0;
            }
            i += 1.0;
        }
    }

    fn line(&mut self, x: f64, y: f64, x2: f64, y2: f64, n: f64) {
        let l = (x2 - x).abs().max((y2 - y).abs()).max(1.0);
        let steps = l.floor() as i32;
        for i in 0..=steps {
            let t = i as f64 / l;
            self.set(x + 0.5 + (x2 - x) * t, y + 0.5 + (y2 - y) * t, n);
        }
    }

    fn glow(&mut self, x: i32, y: i32, r: i32, power: f64) {
        let rf = r as f64;
        for i in -r..=r {
            for j in -r..=r {
                let d = ((i * i + j * j) as f64).sqrt() / rf;
                let xi = x + i;
                let yj = y + j;
                if d < 1.0 && xi >= 0 && yj >= 0 && (xi as usize) < self.w && (yj as usize) < self.h
                {
                    let idx = yj as usize * self.w + xi as usize;
                    self.points[idx] += (power * (1.0 - d).powi(2)) as f32;
                }
            }
        }
    }

    fn ridge(&mut self, coords: &[(i32, i32)], base: f64, haze: f64, rough: f64, edge: f64) {
        let mut wobble = 0.0;
        for k in 0..coords.len().saturating_sub(1) {
            let (x, y) = coords[k];
            let (x2, y2) = coords[k + 1];
            for i in x..x2 {
                wobble = wobble * 0.68 + (self.random() - 0.5) * rough;
                let height =
                    (y as f64 + ((y2 - y) as f64 * (i - x) as f64) / (x2 - x) as f64 + wobble)
                        .round() as i32;
                for j in height..(self.h as i32) {
                    let frac = ((j - height) as f64 / 18.0).min(1.0);
                    self.set(i as f64, j as f64, base + haze * frac);
                }
                if edge != 0.0 && (y2 > y) == (i < 316) {
                    let len = self.roll(4) + 1;
                    for j in 0..len {
                        self.set(
                            i as f64,
                            (height + j) as f64,
                            base + (1.0 - j as f64 / len as f64) * edge,
                        );
                    }
                }
            }
        }
    }

    fn pine(&mut self, x: f64, base: f64, height: f64, tone: f64) {
        let y = base - height;
        self.rect(x, y, 1.0, height, tone);
        let h_int = height.ceil() as i32;
        for k in 2..h_int {
            if (k as f64) >= height {
                break;
            }
            let mult = if k % 4 == 0 { 0.85 } else { 1.0 };
            let l = (mult * (k as f64) * 0.19 + self.random() * 0.9).floor();
            let d1 = self.roll(2) as f64;
            let d2 = self.roll(2) as f64;
            self.line(x, y + k as f64 - 1.0, x - l, y + k as f64 + d1, tone);
            self.line(x, y + k as f64 - 1.0, x + l, y + k as f64 + d2, tone);
        }
    }

    fn spire(&mut self, x: i32, base: i32, height: i32, r: i32, lit: bool) {
        let y = base - height;
        self.rect(
            (x - r) as f64,
            (y + 6) as f64,
            (2 * r + 1) as f64,
            (height - 5) as f64,
            1.53,
        );
        self.rect(
            (x - r) as f64,
            (y + 7) as f64,
            2.0,
            (height - 6) as f64,
            3.0,
        );
        for i in -r..=r {
            self.line((x + i) as f64, (y + 8) as f64, x as f64, y as f64, 1.34);
        }
        self.line((x - r) as f64, (y + 7) as f64, x as f64, y as f64, 3.8);
        self.line(x as f64, y as f64, x as f64, (y - 3) as f64, 1.8);
        self.rect(
            (x - r - 1) as f64,
            (y + 7) as f64,
            (2 * r + 3) as f64,
            1.0,
            1.1,
        );
        self.rect(
            (x - r - 1) as f64,
            (y + 9) as f64,
            (2 * r + 3) as f64,
            1.0,
            1.25,
        );
        let mut k = y + 12;
        while k < base - 1 {
            let mut i = x - r + 1;
            while i < x + r {
                let tone = if self.roll(3) == 0 { 6.7 } else { 0.6 };
                self.rect(i as f64, k as f64, 1.0, 2.0, tone);
                i += 2;
            }
            k += 4;
        }
        if lit {
            self.rect((x - 1) as f64, (y - 6) as f64, 3.0, 3.0, 8.5);
            self.rect(x as f64, (y - 8) as f64, 1.0, 7.0, 11.0);
            self.glow(x, y - 5, 12, 3.8);
            for kk in 0..(y - 8) {
                self.set(x as f64, kk as f64, 5.6);
            }
            self.line(
                (x - 4) as f64,
                (y - 5) as f64,
                (x + 4) as f64,
                (y - 5) as f64,
                8.1,
            );
            self.set(x as f64, (y - 5) as f64, 12.0);
        } else if height >= 17 {
            self.line(
                x as f64,
                (y - 3) as f64,
                (x + 4) as f64,
                (y - 2) as f64,
                2.0,
            );
            self.line(
                (x + 1) as f64,
                (y - 2) as f64,
                (x + 6) as f64,
                (y - 2) as f64,
                2.0,
            );
            self.set((x + 1) as f64, (y - 1) as f64, 2.0);
        }
    }

    /// Quantizes the field with the 4x4 Bayer matrix into a straight-BGRA `RgbaImage`
    /// (with `pixel = [b, g, r, a]` as required by `gpui::RenderImage`), optionally applying
    /// integer nearest-neighbor upscaling (`scale`) and an alpha mask function.
    fn paint_bgra(
        &self,
        colors: &[[u8; 3]; 13],
        scale: usize,
        weight: impl Fn(f64, usize, usize) -> f64,
        alpha_mask: impl Fn(usize, usize) -> u8,
    ) -> RgbaImage {
        let out_w = (self.w * scale) as u32;
        let out_h = (self.h * scale) as u32;
        let mut img = RgbaImage::new(out_w, out_h);
        for y in 0..self.h {
            for x in 0..self.w {
                let raw = self.points[y * self.w + x] as f64;
                let v = weight(raw, x, y);
                let threshold = (BAYER[(x % 4) + (y % 4) * 4] as f64 + 0.5) / 16.0;
                let index = clamp((v + threshold).floor(), 0.0, 12.0) as usize;
                let [r, g, b] = colors[index];
                let a = alpha_mask(x, y);
                let px = Rgba([b, g, r, a]);
                for sy in 0..scale {
                    for sx in 0..scale {
                        img.put_pixel((x * scale + sx) as u32, (y * scale + sy) as u32, px);
                    }
                }
            }
        }
        img
    }
}

/// Renders the masthead Rift panorama (448x72 upscaled 2x nearest-neighbor to 896x144 BGRA)
/// with the exact left & bottom CSS mask fades baked into the alpha channel.
pub fn render_rift_bgra(light: &Atmosphere) -> RgbaImage {
    let w = 448usize;
    let h = 72usize;
    let mut d = Atlas::new(w, h, 807);

    let mx = light.mx;
    let my = light.my;
    let sun = light.sun;
    let stars = light.stars;
    let daylight = light.daylight;

    for y in 0..h {
        for x in 0..w {
            let west = clamp(1.0 - (x as f64 - mx as f64).abs() / 255.0, 0.0, 1.0);
            let lum = 1.5 + west * 1.1 + (y.min(46) as f64) * 0.085 + daylight * 1.72;
            d.set(x as f64, y as f64, lum);
        }
    }
    d.glow(
        mx,
        my,
        if sun { 80 } else { 110 },
        if sun { 1.7 } else { 3.05 },
    );

    for i in 0..190 {
        let x = d.roll(w as i32);
        let y = d.roll(39);
        let v = 4.6 + d.random() * 3.5;
        if stars == 0.0 {
            continue;
        }
        let l = d.points[y as usize * w + x as usize] as f64;
        let sv = mix(l, v, stars);
        d.set(x as f64, y as f64, sv);
        if i % 27 == 0 {
            let s7 = mix(l, 7.0, stars);
            d.line((x - 1) as f64, y as f64, (x + 1) as f64, y as f64, s7);
            d.line(x as f64, (y - 1) as f64, x as f64, (y + 1) as f64, s7);
            d.set(x as f64, y as f64, mix(l, 10.0, stars));
            d.glow(x, y, 6, stars);
        }
    }

    if sun {
        for y in 0..52 {
            for x in 204..411 {
                let dx = x as f64 - mx as f64;
                let dy = y as f64 - my as f64;
                let angle = dy.atan2(dx);
                let r = dx.hypot(dy);
                let rays = (angle * 6.0 + 0.51).cos().abs().powi(14);
                let add = rays * clamp(1.0 - r / 88.0, 0.0, 1.0) * 0.88
                    + 1.4 * clamp((23.0 - r) / 10.0, 0.0, 1.0);
                d.points[w * y + x] += add as f32;
            }
        }
    }

    let disc_r = if sun { 14.0 } else { 15.6 };
    for x in -16..=16 {
        for y in -16..=16 {
            let radius = ((x * x + y * y) as f64).sqrt();
            if radius < disc_r {
                let val = if sun {
                    if radius > 12.2 {
                        10.3
                    } else {
                        12.0 - clamp((y as f64 - 1.0) / 13.0, 0.0, 1.0)
                    }
                } else {
                    11.55 - (y as f64) * 0.046
                };
                d.set((x + mx) as f64, (y + my) as f64, val);
            }
        }
    }

    for _ in 0..45 {
        let x = d.roll(380) + 50;
        let y = d.roll(29) + 6;
        let visible = (x - mx).abs() > 36;
        for _ in 0..4 {
            let a = d.roll(26) + 5;
            let xx = x as f64 - (a as f64) / 2.0 + d.roll(20) as f64;
            let yy = y as f64 + d.roll(4) as f64;
            if visible {
                let sample = d.points[y as usize * w + (x as usize).min(w - 1)] as f64;
                d.rect(xx, yy, a as f64, 1.0, (sample + 0.65).min(8.7));
            }
        }
    }

    if sun {
        for &(x, y, size) in &[
            (169, 17, 13),
            (230, 10, 8),
            (255, 21, 10),
            (292, 34, 6),
            (363, 29, 9),
            (391, 11, 11),
        ] {
            if (x - mx).abs() < size * 2 {
                for _ in 0..22 {
                    d.random();
                }
                continue;
            }
            for _ in 0..11 {
                let a = d.roll(4 * size) - 2 * size;
                let r = 2 + (d.random() * (size as f64 * 0.8)).floor() as i32;
                for i in -r..=r {
                    let alt = ((r * r - i * i) as f64).sqrt().floor() as i32;
                    d.rect(
                        (x + a + i) as f64,
                        (y - alt) as f64,
                        1.0,
                        (alt + 1) as f64,
                        8.35,
                    );
                    d.set((x + a + i) as f64, (y - alt) as f64, 9.0);
                }
            }
            d.rect(
                (x - 2 * size - 5) as f64,
                (y + 1) as f64,
                (4 * size + 11) as f64,
                1.0,
                7.8,
            );
        }
    }

    for &(x, y, n) in &[
        (-31, 1, 25),
        (-21, 2, 18),
        (-11, 4, 12),
        (7, -3, 26),
        (14, -4, 16),
        (-2, 8, 19),
        (-26, 8, 16),
    ] {
        d.rect((x + mx) as f64, (y + my) as f64, n as f64, 1.0, 8.85);
    }

    d.set_seed(425);
    d.ridge(
        &[
            (0, 40),
            (135, 27),
            (171, 34),
            (202, 20),
            (227, 38),
            (252, 22),
            (265, 32),
            (276, 25),
            (286, 36),
            (295, 29),
            (314, 44),
            (349, 24),
            (355, 32),
            (382, 25),
            (404, 31),
            (448, 21),
        ],
        5.2,
        2.1,
        2.0,
        1.4,
    );
    d.ridge(
        &[
            (0, 40),
            (134, 32),
            (168, 16),
            (176, 23),
            (185, 18),
            (215, 45),
            (241, 32),
            (273, 47),
            (288, 41),
            (305, 52),
            (342, 33),
            (378, 43),
            (420, 20),
            (448, 36),
        ],
        3.8,
        2.35,
        2.2,
        1.2,
    );
    d.ridge(
        &[
            (0, 29),
            (150, 36),
            (179, 25),
            (196, 40),
            (220, 46),
            (247, 40),
            (281, 52),
            (297, 54),
            (323, 52),
            (360, 42),
            (388, 38),
            (448, 25),
        ],
        2.6,
        2.42,
        1.5,
        0.0,
    );

    for _ in 0..150 {
        let x = d.roll(316) + 135;
        let y = 54 - (((310 - x).abs() as f64) * 0.105).floor() as i32;
        let h_tree = 2 + d.roll(6);
        d.pine(x as f64, y as f64, h_tree as f64, 3.12);
    }

    let refl_center = (mx as f64 + 311.0) / 2.0;
    for x in 207..405 {
        for y in 54..h {
            let val = 3.5
                + (3.0 + daylight * 1.6) * (-((refl_center - x as f64).abs()) / 19.0).exp()
                - 0.09 * (y - 54) as f64;
            d.set(x as f64, y as f64, val);
        }
    }
    for _ in 0..130 {
        let x = d.roll(122) + 252;
        let y = 54 + d.roll(17);
        let rw = 1 + d.roll(7);
        let tone = if (x as f64 - refl_center).abs() < 10.0 {
            6.0 + d.random() * 4.0
        } else {
            3.0 + d.random() * 2.0
        };
        d.rect(x as f64, y as f64, rw as f64, 1.0, tone);
    }

    d.set_seed(855);
    d.spire(349, 49, 17, 2, false);
    d.spire(374, 40, 23, 3, false);
    d.spire(357, 44, 21, 2, false);
    d.rect(352.0, 32.0, 27.0, 13.0, 1.6);
    d.rect(351.0, 34.0, 29.0, 1.0, 1.0);
    for x in (352..380).step_by(3) {
        d.rect(x as f64, 31.0, 2.0, 2.0, 1.6);
    }
    d.spire(365, 42, 27, 4, true);
    d.spire(379, 41, 17, 2, false);
    d.rect(323.0, 46.0, 41.0, 2.0, 1.6);
    for i in 0..4 {
        let x = 323 + 10 * i;
        for j in 0..10 {
            let arch_h = 6.0 - (24.0 - (j as f64 - 4.5).powi(2)).max(0.0).sqrt();
            d.rect((x + j) as f64, 48.0, 1.0, arch_h, 1.6);
        }
        d.rect((x - 1) as f64, 48.0, 2.0, 10.0, 1.6);
        d.rect((x - 1) as f64, 44.0, 2.0, 2.0, 1.6);
    }

    d.ridge(
        &[
            (0, 38),
            (173, 42),
            (221, 55),
            (252, 50),
            (285, 58),
            (292, 61),
            (300, 74),
            (319, 74),
            (330, 54),
            (343, 51),
            (351, 40),
            (369, 39),
            (382, 35),
            (398, 43),
            (411, 36),
            (448, 27),
        ],
        1.45,
        0.85,
        1.2,
        0.9,
    );
    for x in (221..259).step_by(4) {
        let ht = 4 + d.roll(10);
        d.pine(x as f64, 54.0, ht as f64, 1.7);
    }
    for x in (382..440).step_by(3) {
        let ht = 4 + d.roll(12);
        d.pine(x as f64, 41.0, ht as f64, 1.5);
    }
    for _ in 0..17 {
        let rx = 352 + d.roll(28);
        let ry = 35 + d.roll(8);
        d.rect(rx as f64, ry as f64, 1.0, 1.0, 7.0);
    }
    for _ in 0..4 {
        let x = 250 + d.roll(26);
        let y = 11 + d.roll(11);
        d.line(x as f64, y as f64, (x + 2) as f64, (y + 1) as f64, 1.7);
        d.line(
            (x + 2) as f64,
            (y + 1) as f64,
            (x + 4) as f64,
            (y - 1) as f64,
            1.7,
        );
    }

    d.ridge(
        &[
            (0, 25),
            (155, 32),
            (184, 46),
            (201, 42),
            (231, 57),
            (253, 57),
            (269, 63),
            (283, 64),
            (304, 75),
            (328, 70),
            (351, 55),
            (382, 52),
            (407, 39),
            (427, 45),
            (448, 33),
        ],
        0.43,
        0.2,
        2.0,
        0.0,
    );
    for _ in 0..105 {
        let x1 = d.roll(160) + 117;
        let h1 = d.roll(20) as f64 + 3.0 + (278 - x1) as f64 * 0.18;
        d.pine(x1 as f64, 67.0, h1, 0.4);
        let x2 = d.roll(98) + 352;
        let h2 = d.roll(19) as f64 + 2.0 + (x2 - 352) as f64 * 0.36;
        d.pine(x2 as f64, 61.0, h2, 0.3);
    }
    for &(x, y, a) in &[
        (251, 56, 27),
        (240, 60, 37),
        (215, 62, 43),
        (401, 53, 31),
        (408, 49, 39),
        (417, 52, 30),
        (371, 64, 15),
        (383, 57, 20),
    ] {
        d.pine(x as f64, (y + 5) as f64, a as f64, 0.3);
    }

    d.paint_bgra(
        &light.colors,
        2,
        |v, x, _y| {
            let left = (x as f64 - 65.0) / 183.0;
            let right = (462.0 - x as f64) / 43.0;
            v * clamp(left.min(right), 0.0, 1.0)
        },
        |x, y| {
            // Replicates CSS mask-image:
            // linear-gradient(to right, transparent 5%, black 62%) intersect
            // linear-gradient(to top, transparent 0%, black 16%)
            let fx = x as f64 / (w as f64);
            let left_fade = clamp((fx - 0.05) / (0.62 - 0.05), 0.0, 1.0);
            let fy_from_bottom = (h - 1 - y) as f64 / (h as f64);
            let bottom_fade = clamp(fy_from_bottom / 0.16, 0.0, 1.0);
            (left_fade * bottom_fade * 255.0).round() as u8
        },
    )
}

/// Renders a 168x540 widescreen side valley (west: citadel + cascades, east: stone viaduct + crystal shrine).
pub fn render_valley_bgra(light: &Atmosphere, east: bool) -> RgbaImage {
    let w = 168usize;
    let h = 540usize;
    let mut d = Atlas::new(w, h, if east { 734 } else { 5255 });
    let stars = light.stars;
    let daylight = light.daylight;

    let polyline = |d: &mut Atlas, path: &[(i32, i32)], color: f64| {
        for i in 1..path.len() {
            d.line(
                path[i - 1].0 as f64,
                path[i - 1].1 as f64,
                path[i].0 as f64,
                path[i].1 as f64,
                color,
            );
        }
    };

    let star = |d: &mut Atlas, x: i32, y: i32, r: i32, b: f64| {
        d.glow(x, y, 5 * r, 1.7);
        d.line((x - r) as f64, y as f64, (x + r) as f64, y as f64, b * 0.78);
        d.line(
            x as f64,
            (y - r - 1) as f64,
            x as f64,
            (y + r + 1) as f64,
            b * 0.82,
        );
        d.set(x as f64, y as f64, b);
    };

    let pennant = |d: &mut Atlas, x: i32, y: i32, s: i32, dir: i32| {
        d.line(x as f64, y as f64, x as f64, (y + s * 2) as f64, 1.25);
        let limit = (s as f64 * 1.6).ceil() as i32;
        for j in 0..limit {
            if (j as f64) >= s as f64 * 1.6 {
                break;
            }
            let alt = y + 1 + (0.13 * s as f64 * (j as f64 / 3.0).sin()).round() as i32;
            let rh = (s as f64 * 0.51 - j as f64 / 3.0).ceil().max(0.0);
            d.rect((x + dir * j) as f64, alt as f64, 1.0, rh, 1.2);
            if (j as f64) < s as f64 * 0.7 {
                d.set((x + dir * j) as f64, (alt + 1) as f64, 2.4);
            }
        }
    };

    let fort = |d: &mut Atlas, x: i32, base: i32, half: i32, height: i32| {
        let y = base - height;
        d.rect(
            (x - half) as f64,
            y as f64,
            (2 * half + 1) as f64,
            height as f64,
            1.3,
        );
        d.rect((x + 1) as f64, y as f64, half as f64, height as f64, 2.25);
        for k in (0..height).step_by(8) {
            d.rect(
                (x - half - 1) as f64,
                (y + k) as f64,
                (2 * half + 3) as f64,
                1.0,
                0.95,
            );
        }
        let mut k = -half;
        while k <= half {
            d.rect((x + k) as f64, (y - 2) as f64, 2.0, 2.0, 1.35);
            k += 4;
        }
        let mut kx = -half + 2;
        while kx < half {
            let mut j = 4;
            while j < height - 1 {
                let lit = d.roll(4) == 1;
                d.rect(
                    (x + kx) as f64,
                    (y + j) as f64,
                    1.0,
                    3.0,
                    if lit { 7.2 } else { 0.68 },
                );
                if lit {
                    d.glow(x + kx, y + j, 4, 1.0);
                }
                j += 8;
            }
            kx += 4;
        }
    };

    let falls = |d: &mut Atlas, x: i32, y: i32, width: i32, length: i32, lightness: f64| {
        let end = y + length;
        for j in 0..width {
            let a = lightness + d.random() * 0.86 - 0.43;
            let gap = d.roll(9) == 0;
            let offset = d.roll(4);
            for k in 0..length {
                if gap && k > 16 {
                    continue;
                }
                let rise = k as f64 / length as f64;
                let drift = ((j as f64 / width as f64 - 0.5)
                    * (4.0 - (4.0 - k as f64 / 2.0).abs()).max(0.0))
                .floor() as i32;
                let v = a + 0.55 * (rise * 6.0).cos() + d.random() * 0.33 + rise * 0.6;
                d.set((x + j + drift) as f64, (y + k + offset) as f64, v);
            }
        }
        for _ in 0..(width * 3) {
            let xx = x + d.roll(width);
            let yy = y + d.roll((length - 8).max(1));
            let rh = 1 + d.roll(7);
            d.rect(xx as f64, yy as f64, 1.0, rh as f64, lightness + 1.03);
        }
        d.rect(
            (x - 1) as f64,
            y as f64,
            (width + 2) as f64,
            1.0,
            lightness + 1.4,
        );
        d.glow(x + (width >> 1), end, 23, 1.15);
        for _ in 0..(width * 3) {
            let xx = x + d.roll(width + 14) - 7;
            let yy = end - d.roll(7);
            let rw = 1 + d.roll(3);
            let tone = lightness + d.random() * 0.72;
            d.rect(xx as f64, yy as f64, rw as f64, 1.0, tone);
        }
    };

    let clouds = |d: &mut Atlas, x: i32, y: i32, l: i32, n: f64| {
        for j in 0..l {
            let t = j as f64 / l as f64;
            let base = (t * std::f64::consts::PI).sin();
            let hh = ((5.0 + (t * 20.0).cos() * 1.8 + (t * 35.0).sin() * 1.2 + d.random()) * base)
                .floor() as i32;
            for k in 0..hh {
                d.add(
                    (x + j) as f64,
                    (y - k) as f64,
                    n * base * (0.53 + k as f64 / hh as f64),
                );
            }
        }
        for _ in 0..20 {
            let xx = x - 8 + d.roll(l.max(1));
            let yy = y + d.roll(4);
            let span = d.roll(20);
            for j in 0..span {
                d.add((xx + j) as f64, yy as f64, n * 0.42);
            }
        }
    };

    let cliffs =
        |d: &mut Atlas, path: &[(i32, i32)], base: f64, depth: f64, dir: i32| -> Vec<Option<i32>> {
            let mut heights = vec![None; w];
            for k in 1..path.len() {
                let (x, y) = path[k - 1];
                let (x2, y2) = path[k];
                let mut offset = 0;
                for i in x..x2 {
                    if d.roll(4) == 0 {
                        offset = d.roll(6) - 3;
                    }
                    let top = mix(y as f64, y2 as f64, (i - x) as f64 / (x2 - x) as f64).round()
                        as i32
                        + offset
                        + d.roll(2);
                    if i >= 0 && (i as usize) < w {
                        heights[i as usize] = Some(top);
                    }
                    let crag = d.random() * 0.48
                        + (i as f64 * 0.68).sin() * 0.22
                        + (i as f64 * 0.28).cos() * 0.18;
                    let len = (d.roll(80) + 10) as f64;
                    for j in top..(h as i32) {
                        let amt = clamp(1.0 - (j - top) as f64 / len, 0.0, 1.0) * crag;
                        let v = base + depth * clamp((j - top) as f64 / 100.0, 0.0, 1.0) + amt;
                        d.set(i as f64, j as f64, v);
                    }
                    if (y2 > y) == (dir > 0) {
                        let rh = 1 + d.roll(4);
                        d.rect(i as f64, top as f64, 1.0, rh as f64, base + 1.1);
                    }
                    if d.roll(4) == 0 {
                        let ph = d.roll(13) + 4;
                        d.pine(i as f64, (top + 2) as f64, ph as f64, base + 0.14);
                    }
                }
            }
            heights
        };

    let woods = |d: &mut Atlas, path: &[(i32, i32)], base: f64, n: i32, width: i32, factor: f64| {
        let surface = cliffs(d, path, base, 0.25, 1);
        for _ in 0..n {
            let x = d.roll(w as i32);
            if let Some(Some(sy)) = surface.get(x as usize) {
                let height = (d.roll(width) + 6) as f64 * factor;
                let tone = base + d.random() * 0.24;
                d.pine(x as f64, (*sy + 3) as f64, height, tone);
            }
        }
    };

    let arch = |d: &mut Atlas, x: i32, y: i32, r: i32, tone: f64| {
        for j in -r..=r {
            let rise = r as f64 - ((r * r - j * j).max(0) as f64).sqrt();
            d.rect((x + j) as f64, y as f64, 1.0, rise + 4.0, tone);
            d.set((x + j) as f64, y as f64 + rise.round() + 3.0, tone + 0.88);
        }
        for a in [-1, 1] {
            let p = x + a * r;
            d.rect((p - 2) as f64, y as f64, 5.0, 120.0, tone);
            d.rect((p - 3) as f64, (y + r + 2) as f64, 7.0, 3.0, tone + 0.25);
            d.rect((p - 2) as f64, y as f64, 1.0, 80.0, tone + 0.91);
        }
    };

    let horizon = if east { 205.0 } else { 184.0 };
    for y in 0..h {
        for x in 0..w {
            let height = clamp(y as f64 / horizon, 0.0, 1.0);
            d.set(
                x as f64,
                y as f64,
                1.05 + daylight * 0.85
                    + 4.78 * height
                    + 0.5 * (y as f64 * 0.022 + x as f64 * 0.011).cos(),
            );
        }
    }
    d.glow(if east { 74 } else { 77 }, horizon as i32 - 22, 100, 2.12);

    for i in 0..230 {
        let x = d.roll(w as i32);
        let y = d.roll(182);
        if i % 39 == 0 {
            if stars > 0.0 {
                let b = d.field(x as f64, y as f64) + stars * 5.0;
                star(&mut d, x, y, 1, b);
            }
        } else {
            let inc = d.random() * stars * 5.0;
            d.add(x as f64, y as f64, inc);
        }
    }

    for _ in 0..16 {
        let x = d.roll(202) - 48;
        let y = d.roll(147) + 26;
        let l = d.roll(64) + 27;
        clouds(&mut d, x, y, l, 0.17 + daylight * 0.68);
    }

    if east {
        d.ridge(
            &[
                (0, 147),
                (16, 112),
                (21, 124),
                (29, 120),
                (58, 177),
                (74, 169),
                (91, 191),
                (114, 148),
                (132, 178),
                (153, 131),
                (168, 144),
            ],
            3.82,
            1.38,
            3.8,
            1.4,
        );
        d.ridge(
            &[
                (0, 178),
                (21, 155),
                (32, 183),
                (49, 161),
                (58, 175),
                (67, 164),
                (98, 221),
                (114, 163),
                (129, 136),
                (147, 146),
                (168, 108),
            ],
            3.1,
            1.5,
            3.1,
            0.9,
        );
    } else {
        d.ridge(
            &[
                (0, 111),
                (47, 166),
                (69, 145),
                (101, 185),
                (128, 126),
                (137, 137),
                (151, 118),
                (168, 142),
            ],
            3.82,
            1.38,
            3.8,
            1.4,
        );
        d.ridge(
            &[
                (0, 138),
                (26, 179),
                (60, 152),
                (68, 172),
                (85, 153),
                (92, 183),
                (110, 200),
                (143, 168),
                (168, 158),
            ],
            3.1,
            1.5,
            3.1,
            0.9,
        );
    }

    for _ in 0..7 {
        let x = (if east { 53 } else { 81 }) + d.roll(39);
        let y = 91 + d.roll(28);
        let l = d.roll(3) + 1;
        d.line((x - l) as f64, y as f64, x as f64, (y + 1) as f64, 1.35);
        d.line(
            x as f64,
            (y + 1) as f64,
            (x + l + 1) as f64,
            (y - 1) as f64,
            1.35,
        );
    }

    if east {
        cliffs(
            &mut d,
            &[
                (0, 152),
                (28, 183),
                (34, 203),
                (49, 207),
                (55, 244),
                (80, 257),
                (97, 212),
                (137, 182),
                (168, 175),
            ],
            2.72,
            1.75,
            1,
        );
    } else {
        cliffs(
            &mut d,
            &[
                (0, 146),
                (37, 181),
                (51, 179),
                (90, 218),
                (105, 220),
                (114, 199),
                (139, 198),
                (143, 160),
                (168, 146),
            ],
            2.72,
            1.75,
            1,
        );
    }

    if !east {
        falls(&mut d, 115, 204, 5, 80, 4.76);
        falls(&mut d, 125, 204, 2, 63, 4.8);
        d.spire(64, 217, 46, 5, false);
        d.spire(17, 184, 63, 4, false);
        fort(&mut d, 43, 223, 21, 54);
        fort(&mut d, 60, 221, 16, 24);
        d.spire(55, 195, 61, 4, false);
        fort(&mut d, 39, 183, 10, 40);
        let beacon: Vec<f64> = (0..94).map(|y| d.field(39.0, y as f64)).collect();
        d.spire(39, 157, 58, 6, true);
        for (y, v) in beacon.into_iter().enumerate() {
            let cur = d.field(39.0, y as f64);
            d.set(
                39.0,
                y as f64,
                mix(v, cur, clamp((y as f64 - 39.0) / 50.0, 0.0, 1.0)),
            );
        }
        d.spire(26, 182, 53, 4, false);
        d.spire(49, 184, 38, 3, false);
        pennant(&mut d, 25, 118, 9, 1);
        d.spire(72, 200, 30, 3, false);
        fort(&mut d, 31, 225, 8, 34);
        fort(&mut d, 7, 200, 10, 58);
        for i in 0..4 {
            let x = 8 + i * 12;
            let sh = 28 + d.roll(20);
            d.spire(x, 204, sh, 3, false);
        }
        cliffs(
            &mut d,
            &[
                (0, 184),
                (16, 190),
                (50, 208),
                (58, 225),
                (82, 229),
                (89, 280),
                (111, 295),
                (134, 261),
                (148, 258),
                (160, 237),
                (168, 234),
            ],
            1.54,
            1.92,
            1,
        );
        falls(&mut d, 52, 228, 3, 73, 4.62);
        falls(&mut d, 60, 228, 12, 93, 5.7);
        falls(&mut d, 75, 230, 4, 91, 5.0);
        cliffs(
            &mut d,
            &[
                (0, 227),
                (17, 241),
                (25, 280),
                (38, 291),
                (53, 314),
                (76, 319),
                (92, 308),
                (110, 312),
                (124, 293),
                (148, 282),
                (168, 280),
            ],
            1.73,
            2.0,
            1,
        );
        for _ in 0..130 {
            let x = 30 + d.roll(93);
            let y = 317 + d.roll(15);
            let rw = d.roll(9) + 1;
            let tone = 3.8 + d.random() * 1.32;
            d.rect(x as f64, y as f64, rw as f64, 1.0, tone);
        }
        d.glow(69, 320, 36, 1.95);
        falls(&mut d, 81, 330, 6, 96, 4.45);
        falls(&mut d, 92, 328, 14, 114, 4.68);
        falls(&mut d, 112, 329, 3, 110, 4.45);
        woods(
            &mut d,
            &[
                (0, 292),
                (18, 326),
                (46, 334),
                (60, 345),
                (71, 388),
                (93, 429),
                (111, 422),
                (122, 392),
                (134, 348),
                (147, 338),
                (168, 298),
            ],
            1.14,
            100,
            34,
            1.0,
        );
    } else {
        d.spire(83, 258, 37, 3, false);
        d.spire(67, 261, 53, 3, false);
        fort(&mut d, 77, 261, 13, 16);
        cliffs(
            &mut d,
            &[
                (0, 218),
                (46, 237),
                (64, 251),
                (87, 246),
                (98, 202),
                (115, 201),
                (132, 178),
                (143, 168),
                (168, 171),
            ],
            2.25,
            2.1,
            -1,
        );
        falls(&mut d, 52, 249, 7, 102, 4.62);
        falls(&mut d, 61, 251, 3, 105, 4.34);
        for i in 0..3 {
            arch(&mut d, 19 + i * 40, 269, 20, 1.23);
        }
        d.rect(0.0, 265.0, 131.0, 5.0, 1.04);
        d.rect(0.0, 265.0, 131.0, 1.0, 3.47);
        for i in 0..12 {
            let x = i * 10 + 8;
            d.rect(x as f64, 261.0, 2.0, 5.0, 1.27);
            if i % 3 == 0 {
                d.rect(x as f64, 259.0, 2.0, 2.0, 8.35);
                d.glow(x, 260, 6, 1.6);
            }
        }
        fort(&mut d, 120, 248, 14, 66);
        fort(&mut d, 111, 200, 5, 40);
        fort(&mut d, 129, 210, 5, 54);
        for s in [-1i32, 1i32] {
            let x = 120 + 10 * s;
            for j in 0..20 {
                let span = ((j as f64 * 0.23).floor() as i32).max(1);
                let base = x + (s as f64 * (20 - j) as f64 * 0.16).round() as i32;
                d.rect(
                    (base - span) as f64,
                    (140 + j) as f64,
                    (span * 2) as f64,
                    1.0,
                    1.26,
                );
                d.set((base - s * span) as f64, (140 + j) as f64, 3.9);
            }
            polyline(
                &mut d,
                &[
                    (120 + s * 15, 171),
                    (120 + s * 17, 187),
                    (120 + s * 17, 206),
                    (120 + s * 23, 215),
                ],
                0.85,
            );
        }
        for k in -6..=6 {
            let len = ((1.0 - (k as f64).abs() / 7.0) * 16.0).round() as i32;
            d.rect(
                (120 + k) as f64,
                (142 - len) as f64,
                1.0,
                (2 * len + 1) as f64,
                if k < 0 { 8.23 } else { 6.1 },
            );
        }
        d.line(120.0, 126.0, 120.0, 158.0, 10.0);
        for y in 81..=126 {
            let cur = d.field(120.0, y as f64);
            d.set(120.0, y as f64, mix(cur, 5.6, (y - 81) as f64 / 45.0));
        }
        d.glow(120, 141, 25, 2.45);
        star(&mut d, 119, 134, 3, 11.0);
        d.rect(119.0, 164.0, 3.0, 14.0, 6.42);
        star(&mut d, 120, 172, 1, 8.4);
        d.spire(149, 235, 65, 4, false);
        pennant(&mut d, 149, 158, 9, -1);
        cliffs(
            &mut d,
            &[
                (0, 232),
                (12, 245),
                (34, 261),
                (37, 324),
                (46, 374),
                (61, 394),
                (85, 363),
                (89, 298),
                (99, 275),
                (108, 226),
                (133, 218),
                (151, 209),
                (168, 180),
            ],
            1.24,
            2.05,
            -1,
        );
        for i in 0..5 {
            let x = 93 + i * 4;
            d.rect(x as f64, (264 - i * 6) as f64, 7.0, 3.0, 1.93);
            d.rect(x as f64, (264 - i * 6) as f64, 6.0, 1.0, 3.82);
        }
        d.glow(68, 379, 66, 2.25);
        for _ in 0..95 {
            let rx = 36 + d.roll(55);
            let ry = 378 + d.roll(38);
            let rw = 1 + d.roll(9);
            let tone = 3.05 + d.random() * 1.8;
            d.rect(rx as f64, ry as f64, rw as f64, 1.0, tone);
        }
        woods(
            &mut d,
            &[
                (0, 311),
                (13, 329),
                (26, 383),
                (46, 407),
                (82, 401),
                (94, 350),
                (111, 332),
                (135, 314),
                (146, 289),
                (168, 254),
            ],
            1.08,
            80,
            39,
            1.0,
        );
    }

    if east {
        woods(
            &mut d,
            &[
                (0, 381),
                (21, 401),
                (54, 453),
                (76, 438),
                (98, 414),
                (116, 396),
                (139, 340),
                (168, 349),
            ],
            0.66,
            65,
            53,
            1.0,
        );
    } else {
        woods(
            &mut d,
            &[
                (0, 333),
                (33, 369),
                (64, 405),
                (76, 460),
                (101, 466),
                (135, 391),
                (168, 368),
            ],
            0.66,
            65,
            53,
            1.0,
        );
    }

    for i in 0..120 {
        let x = d.roll(168);
        let y = 300 + d.roll(200);
        if i % 16 == 0 {
            star(&mut d, x, y, 1, 6.1 + stars * 2.0);
        } else {
            let tone = 2.9 + d.random() * 3.2;
            d.set(x as f64, y as f64, tone);
        }
    }

    if east {
        woods(
            &mut d,
            &[
                (0, 451),
                (42, 479),
                (77, 494),
                (120, 432),
                (149, 419),
                (168, 403),
            ],
            0.07,
            70,
            88,
            1.0,
        );
        for &(x, y, a) in &[
            (147, 437, 158),
            (127, 447, 104),
            (99, 485, 101),
            (19, 506, 84),
        ] {
            d.pine(x as f64, y as f64, a as f64, 0.11);
        }
    } else {
        woods(
            &mut d,
            &[
                (0, 417),
                (44, 448),
                (51, 483),
                (97, 501),
                (138, 447),
                (168, 441),
            ],
            0.07,
            70,
            88,
            1.0,
        );
        for &(x, y, a) in &[
            (14, 450, 172),
            (41, 461, 100),
            (37, 445, 124),
            (129, 471, 87),
            (145, 469, 119),
        ] {
            d.pine(x as f64, y as f64, a as f64, 0.11);
        }
    }

    for _ in 0..38 {
        let x = d.roll(150) + 9;
        let y = 331 + d.roll(162);
        let tone = 3.46 + d.random() * 4.0;
        d.set(x as f64, y as f64, tone);
        d.glow(x, y, 5, 1.42);
    }

    for y in 458..h {
        for x in 0..w {
            if (y as f64) > 493.0 + (x as f64 * 0.033).cos() * 12.0 + 3.0 * d.random() {
                d.set(x as f64, y as f64, 0.23);
            }
        }
    }

    d.paint_bgra(
        &light.colors,
        2,
        |v, x, y| {
            let inner = if east { x } else { w - 1 - x } as f64;
            let falloff = clamp(inner / 78.0, 0.0, 1.0);
            let blend = falloff * falloff * (3.0 - 2.0 * falloff);
            let base = clamp((h - y) as f64 / 66.0, 0.0, 1.0);
            v * base
                * blend
                * (0.87 + 0.04 * stars)
                * (0.86 + 0.14 * clamp(y as f64 / 71.0, 0.0, 1.0))
        },
        |x, _y| {
            // Replicates CSS mask-image: linear-gradient(to left/right, transparent, #000 38%)
            let inner_frac = if east {
                x as f64 / (w as f64)
            } else {
                (w - 1 - x) as f64 / (w as f64)
            };
            let fade = clamp(inner_frac / 0.38, 0.0, 1.0);
            (fade * 255.0).round() as u8
        },
    )
}

pub fn build_rift_image(light: &Atmosphere) -> Arc<RenderImage> {
    let img = render_rift_bgra(light);
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

pub fn build_valley_image(light: &Atmosphere, east: bool) -> Arc<RenderImage> {
    let img = render_valley_bgra(light, east);
    Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
}

// ── PATYNA TIME-AWARE PIXEL LANDSCAPE ENGINE ──
// Ported from `docs/patyna-reference.html` with two independent clocks:
// - Civil time (`hour` in `[0, 24)`) drives palette, sun/crescent, night intensity and tower windows.
// - Elapsed motion time (`motion_secs`) drives clouds, birds, star twinkle, fireflies and water ripples.

pub const PATYNA_DEFAULT_SEED: u32 = 4738;
pub const PATYNA_FULL_W: usize = 800;
pub const PATYNA_FULL_H: usize = 382;
pub const PATYNA_ANIM_X: usize = 320;
pub const PATYNA_ANIM_W: usize = 480;
pub const PATYNA_ANIM_H: usize = 82;
pub const PATYNA_HEADER_LOGICAL_W: usize = 448;
pub const PATYNA_HEADER_LOGICAL_H: usize = 72;
pub const PATYNA_VALLEY_LOGICAL_W: usize = 168;
pub const PATYNA_VALLEY_LOGICAL_H: usize = 540;

const PATYNA_SKY_H: usize = 220;
const PATYNA_X_OFFSET: i32 = 352;
const PATYNA_Y_OFFSET: i32 = 5;
const PATYNA_WATERLINE_REF: i32 = 59;
const PATYNA_WATERLINE: i32 = PATYNA_WATERLINE_REF - PATYNA_Y_OFFSET;
const PATYNA_LAKE_ROWS: usize = 18;
const PATYNA_LAKE_MID: f64 = 567.0;

const PATYNA_UI_BASE: [u8; 3] = [0x0B, 0x19, 0x17];
const PATYNA_UI_SURFACE: [u8; 3] = [0x15, 0x2F, 0x29];
const PATYNA_UI_ACCENT: [u8; 3] = [0x66, 0xE5, 0xB2];

const PATYNA_PALETTES: [[[u8; 3]; 14]; 7] = [
    // 0: Night
    [
        [0x0A, 0x19, 0x1B],
        [0x0C, 0x23, 0x2E],
        [0x10, 0x2C, 0x40],
        [0x14, 0x38, 0x51],
        [0x15, 0x48, 0x64],
        [0x1B, 0x60, 0x76],
        [0x23, 0x7A, 0x88],
        [0x38, 0x9A, 0x9D],
        [0x71, 0xBF, 0xBA],
        [0xE5, 0xFF, 0xEE],
        [0x15, 0x42, 0x53],
        [0x10, 0x32, 0x3B],
        [0x0C, 0x26, 0x2A],
        [0x08, 0x19, 0x17],
    ],
    // 1: Blue / Twilight
    [
        [0x0D, 0x23, 0x25],
        [0x10, 0x31, 0x36],
        [0x1C, 0x45, 0x53],
        [0x26, 0x5E, 0x6D],
        [0x48, 0x7B, 0x90],
        [0x69, 0x96, 0xA2],
        [0x7A, 0xB7, 0xB3],
        [0xBF, 0xD9, 0xB4],
        [0xFF, 0xBE, 0x92],
        [0xFF, 0xFA, 0xD4],
        [0x28, 0x56, 0x65],
        [0x18, 0x3F, 0x4A],
        [0x0E, 0x30, 0x36],
        [0x0A, 0x24, 0x23],
    ],
    // 2: Dawn
    [
        [0x10, 0x33, 0x2D],
        [0x1F, 0x53, 0x4A],
        [0x48, 0x73, 0x6A],
        [0x9E, 0x88, 0x6A],
        [0xE5, 0x9B, 0x63],
        [0xFF, 0xC2, 0x7B],
        [0xFF, 0xD9, 0x92],
        [0xFF, 0xE6, 0xAA],
        [0xFF, 0xF3, 0xC4],
        [0xFF, 0xFF, 0xF1],
        [0x96, 0x71, 0x5D],
        [0x47, 0x64, 0x5A],
        [0x23, 0x43, 0x39],
        [0x0D, 0x2B, 0x26],
    ],
    // 3: Morning
    [
        [0x0E, 0x2D, 0x27],
        [0x18, 0x4D, 0x3C],
        [0x21, 0x69, 0x56],
        [0x34, 0x98, 0x77],
        [0x71, 0xC7, 0x8E],
        [0xB4, 0xE7, 0x98],
        [0xEE, 0xED, 0xAB],
        [0xF5, 0xF5, 0xBD],
        [0xFD, 0xFC, 0xDC],
        [0xFF, 0xFF, 0xEA],
        [0x46, 0x8C, 0x69],
        [0x28, 0x62, 0x49],
        [0x16, 0x45, 0x35],
        [0x0A, 0x24, 0x20],
    ],
    // 4: Day
    [
        [0x10, 0x2B, 0x28],
        [0x16, 0x40, 0x3B],
        [0x19, 0x60, 0x57],
        [0x28, 0x87, 0x76],
        [0x44, 0xB9, 0x8B],
        [0x80, 0xE7, 0xAE],
        [0xB8, 0xF2, 0xB1],
        [0xE3, 0xF7, 0xA5],
        [0xFB, 0xF8, 0xC6],
        [0xFF, 0xFC, 0xE7],
        [0x26, 0x78, 0x68],
        [0x19, 0x56, 0x4E],
        [0x12, 0x3E, 0x37],
        [0x0A, 0x24, 0x23],
    ],
    // 5: Late afternoon
    [
        [0x10, 0x2B, 0x28],
        [0x1D, 0x43, 0x3A],
        [0x34, 0x60, 0x4C],
        [0x76, 0x85, 0x52],
        [0xC8, 0xA7, 0x53],
        [0xEB, 0xC5, 0x64],
        [0xF7, 0xDA, 0x7E],
        [0xFF, 0xED, 0xAA],
        [0xFF, 0xF6, 0xDA],
        [0xFF, 0xFF, 0xEE],
        [0x63, 0x75, 0x50],
        [0x35, 0x54, 0x49],
        [0x19, 0x3D, 0x32],
        [0x0D, 0x26, 0x23],
    ],
    // 6: Sunset
    [
        [0x10, 0x27, 0x28],
        [0x1B, 0x39, 0x36],
        [0x4D, 0x56, 0x50],
        [0xA4, 0x61, 0x47],
        [0xE4, 0x76, 0x46],
        [0xFF, 0xA5, 0x55],
        [0xFF, 0xC5, 0x7A],
        [0xFF, 0xDF, 0x94],
        [0xFF, 0xEA, 0xB5],
        [0xFF, 0xF5, 0xCC],
        [0x94, 0x53, 0x3B],
        [0x51, 0x3F, 0x33],
        [0x22, 0x39, 0x34],
        [0x0E, 0x27, 0x25],
    ],
];

const PATYNA_CYCLE: &[(f64, usize, f64)] = &[
    (0.0, 0, 1.0),
    (4.75, 0, 1.0),
    (5.6, 1, 0.35),
    (6.5, 2, 0.05),
    (8.0, 3, 0.0),
    (10.5, 4, 0.0),
    (15.8, 4, 0.0),
    (17.7, 5, 0.0),
    (19.0, 6, 0.0),
    (19.65, 6, 0.08),
    (20.35, 1, 0.38),
    (21.5, 0, 1.0),
    (24.0, 0, 1.0),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatynaEffects {
    pub clouds: bool,
    pub birds: bool,
    pub windows: bool,
    pub stars: bool,
    pub fireflies: bool,
    pub water: bool,
}

impl PatynaEffects {
    pub const ALL: Self = Self {
        clouds: true,
        birds: true,
        windows: true,
        stars: true,
        fireflies: true,
        water: true,
    };

    pub const NONE: Self = Self {
        clouds: false,
        birds: false,
        windows: false,
        stars: false,
        fireflies: false,
        water: false,
    };
}

impl Default for PatynaEffects {
    fn default() -> Self {
        Self::ALL
    }
}

#[derive(Debug, Clone)]
pub struct PatynaPalette {
    pub sky: [[u8; 3]; 10],
    pub mt: [[u8; 3]; 4],
    pub night: f64,
    pub sun: bool,
    pub sx: i32,
    pub sy: i32,
    pub rx: f64,
    pub halo_x: f64,
    pub window_level: f64,
    pub hour: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct ValleyFirefly {
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}

#[inline]
fn smoothstep(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn mix_rgb(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f64 * (1.0 - t) + b[0] as f64 * t).round() as u8,
        (a[1] as f64 * (1.0 - t) + b[1] as f64 * t).round() as u8,
        (a[2] as f64 * (1.0 - t) + b[2] as f64 * t).round() as u8,
    ]
}

#[inline]
fn rgb_to_bgra(rgb: [u8; 3], a: u8) -> [u8; 4] {
    [rgb[2], rgb[1], rgb[0], a]
}

#[inline]
fn bayer_noise(x: i32, y: i32) -> f64 {
    let bx = (x & 3) as usize;
    let by = (y & 3) as usize;
    (BAYER[bx + 4 * by] as f64 + 0.5) / 16.0
}

#[inline]
fn blend_bgra_u8(dst: &mut [u8; 4], rgb: [u8; 3], alpha: f64) {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    if a == 0 {
        return;
    }
    if a >= 255 {
        dst[0] = rgb[2];
        dst[1] = rgb[1];
        dst[2] = rgb[0];
        dst[3] = 255;
        return;
    }
    let inv = 255 - a;
    dst[0] = ((rgb[2] as u32 * a + dst[0] as u32 * inv + 127) / 255) as u8;
    dst[1] = ((rgb[1] as u32 * a + dst[1] as u32 * inv + 127) / 255) as u8;
    dst[2] = ((rgb[0] as u32 * a + dst[2] as u32 * inv + 127) / 255) as u8;
    dst[3] = 255;
}

/// Staggered tower window lighting schedule: rises 18:42..20:57, reverses 04:48..07:03.
pub fn patyna_window_level(raw_hour: f64) -> f64 {
    let h = ((raw_hour % 24.0) + 24.0) % 24.0;
    smoothstep((h - 18.7) / 2.25).max(1.0 - smoothstep((h - 4.8) / 2.25))
}

/// Periodic bird flock progress in `[0, 1)` during seconds `3..15` of every `46 s` cycle.
pub fn patyna_flight_progress(motion_secs: f64) -> Option<f64> {
    let phase = motion_secs.rem_euclid(46.0);
    if (3.0..15.0).contains(&phase) {
        Some((phase - 3.0) / 12.0)
    } else {
        None
    }
}

/// Computes the Patyna palette, celestial coordinates, night intensity and tower light level.
pub fn patyna_palette(raw_hour: f64) -> PatynaPalette {
    let hour = ((raw_hour % 24.0) + 24.0) % 24.0;
    let idx = PATYNA_CYCLE
        .iter()
        .position(|s| s.0 > hour)
        .unwrap_or(PATYNA_CYCLE.len() - 1)
        .max(1);
    let (h0, p0, n0) = PATYNA_CYCLE[idx - 1];
    let (h1, p1, n1) = PATYNA_CYCLE[idx];
    let u = (hour - h0) / (h1 - h0);
    let f = u * u * (3.0 - 2.0 * u);

    let ra = &PATYNA_PALETTES[p0];
    let rb = &PATYNA_PALETTES[p1];
    let mut sky = [[0u8; 3]; 10];
    for i in 0..10 {
        sky[i] = mix_rgb(ra[i], rb[i], f);
    }
    let mut mt = [[0u8; 3]; 4];
    for i in 0..4 {
        mt[i] = mix_rgb(ra[10 + i], rb[10 + i], f);
    }

    let night = n0 + (n1 - n0) * f;
    let sun = (5.6..20.35).contains(&hour);
    let progress = if sun {
        (hour - 5.6) / 14.75
    } else {
        ((hour + 3.65) % 24.0) / 9.25
    };
    let rise = (progress * std::f64::consts::PI)
        .sin()
        .max(0.0)
        .powf(if sun { 0.38 } else { 0.33 });
    let sx = (512.0 + 109.0 * progress).round() as i32;
    let sy = (76.0 - 53.0 * rise).round() as i32;
    let halo_x = 566.0 + (sx as f64 - 566.0) * (rise * 1.6).clamp(0.0, 1.0);
    let rx = if sun { 20.0 } else { 14.0 };

    PatynaPalette {
        sky,
        mt,
        night,
        sun,
        sx,
        sy,
        rx,
        halo_x,
        window_level: patyna_window_level(hour),
        hour,
    }
}

#[derive(Debug, Clone)]
struct PatynaCloud {
    x: f64,
    y: i32,
    w: usize,
    idx: usize,
    heights: Vec<i32>,
    opacity: f64,
}

#[derive(Debug, Clone, Copy)]
struct PatynaStar {
    x: i32,
    y: i32,
    brightness: f64,
    idx: usize,
}

#[derive(Debug, Clone, Copy)]
struct PatynaWindow {
    x: i32,
    y: i32,
    threshold: f64,
}

struct Lcg {
    state: u32,
}

impl Lcg {
    fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    #[inline]
    fn next_f64(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.state as f64) / 4_294_967_296.0
    }
}

fn ridge_y(nodes: &[(f64, f64)], x: f64) -> f64 {
    for i in 1..nodes.len() {
        if nodes[i].0 >= x {
            let (x0, y0) = nodes[i - 1];
            let (x1, y1) = nodes[i];
            return y0 + ((y1 - y0) * (x - x0)) / (x1 - x0);
        }
    }
    90.0
}

struct PixelCanvas<'a> {
    buf: &'a mut [[u8; 4]],
    w: usize,
    h: usize,
    x_offset: i32,
}

struct TowerSpec {
    x_ref: f64,
    y: f64,
    height: f64,
    width: f64,
    col: [u8; 3],
    with_flag: bool,
}

impl<'a> PixelCanvas<'a> {
    fn new(buf: &'a mut [[u8; 4]], w: usize, h: usize, x_offset: i32) -> Self {
        Self {
            buf,
            w,
            h,
            x_offset,
        }
    }

    fn fill_local(&mut self, x: f64, y: f64, rw: f64, rh: f64, rgb: [u8; 3], alpha: f64) {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = x0 + rw.ceil() as i32;
        let y1 = y0 + rh.ceil() as i32;
        let cx0 = x0.max(0) as usize;
        let cy0 = y0.max(0) as usize;
        let cx1 = x1.min(self.w as i32).max(0) as usize;
        let cy1 = y1.min(self.h as i32).max(0) as usize;
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        if alpha >= 0.999 {
            let px = rgb_to_bgra(rgb, 255);
            for yy in cy0..cy1 {
                let row = yy * self.w;
                for xx in cx0..cx1 {
                    self.buf[row + xx] = px;
                }
            }
        } else if alpha > 0.0 {
            for yy in cy0..cy1 {
                let row = yy * self.w;
                for xx in cx0..cx1 {
                    blend_bgra_u8(&mut self.buf[row + xx], rgb, alpha);
                }
            }
        }
    }

    fn fill_ref(&mut self, x_ref: f64, y: f64, rw: f64, rh: f64, rgb: [u8; 3], alpha: f64) {
        self.fill_local(x_ref - self.x_offset as f64, y, rw, rh, rgb, alpha);
    }

    fn draw_pine(&mut self, rng: &mut Lcg, x_ref: f64, y: f64, height: f64, rgb: [u8; 3]) {
        self.fill_ref(x_ref, y - height, 1.0, height + 1.0, rgb, 1.0);
        let h_int = height.ceil() as i32;
        for j in 2..h_int {
            let jf = j as f64;
            if jf >= height {
                break;
            }
            let half_w = (0.3 + rng.next_f64() * 0.7) * jf * 0.26;
            self.fill_ref(
                x_ref - half_w,
                y - height + jf,
                1.0 + 2.0 * half_w,
                1.0,
                rgb,
                1.0,
            );
        }
    }

    fn draw_tower(
        &mut self,
        rng: &mut Lcg,
        pal: &PatynaPalette,
        windows: &mut Vec<PatynaWindow>,
        spec: TowerSpec,
    ) {
        let top = spec.y - spec.height;
        self.fill_ref(
            spec.x_ref - spec.width / 2.0,
            top,
            spec.width,
            spec.height,
            spec.col,
            1.0,
        );
        self.fill_ref(
            spec.x_ref - spec.width / 2.0 - 1.0,
            top,
            spec.width + 2.0,
            2.0,
            spec.col,
            1.0,
        );
        let wi = spec.width as i32;
        let mut i = 0;
        while i < wi {
            self.fill_ref(
                spec.x_ref - spec.width / 2.0 + i as f64,
                top - 2.0,
                2.0,
                2.0,
                spec.col,
                1.0,
            );
            i += 3;
        }
        for j in 0..wi {
            let roof = ((1.0 - ((j as f64 - spec.width / 2.0).abs() / spec.width) * 2.0)
                * spec.width
                * 1.1)
                .floor();
            if roof > 0.0 {
                self.fill_ref(
                    spec.x_ref - spec.width / 2.0 + j as f64,
                    top - roof,
                    1.0,
                    roof,
                    spec.col,
                    1.0,
                );
            }
        }
        self.fill_ref(
            spec.x_ref,
            top - spec.width * 1.6,
            1.0,
            spec.width * 0.65,
            spec.col,
            1.0,
        );
        if spec.with_flag {
            self.fill_ref(
                spec.x_ref,
                top - spec.width * 1.6,
                1.0,
                2.0,
                pal.sky[8],
                1.0,
            );
            self.fill_ref(
                spec.x_ref + 1.0,
                top - spec.width * 1.6,
                4.0,
                1.0,
                PATYNA_UI_ACCENT,
                1.0,
            );
        }
        let mut a = 2;
        while (a as f64) < spec.width - 1.0 {
            let mut k = 4;
            while (k as f64) < spec.height - 4.0 {
                if rng.next_f64() > 0.54 {
                    let threshold = rng.next_f64();
                    let wx =
                        (spec.x_ref - spec.width / 2.0 + a as f64).floor() as i32 - self.x_offset;
                    let wy = (top + k as f64).floor() as i32;
                    windows.push(PatynaWindow {
                        x: wx,
                        y: wy,
                        threshold,
                    });
                    self.fill_local(wx as f64, wy as f64, 1.0, 2.0, pal.mt[2], 1.0);
                }
                k += 6;
            }
            a += 3;
        }
    }
}

/// Minute-cached unified `800x382` Patyna scene ported 1:1 from `docs/patyna-reference.html`.
///
/// The static `1600x764` backdrop (including left/right fortresses, bridges, pine forests and
/// staggered civil-time tower lights) is built once per minute, while the `960x164` animated top
/// strip (`x = 320..800, y = 0..82`) composites stars, clouds, birds, 18-row lake reflections,
/// header tower lights and header fireflies in ~0.15 ms off the GPUI render thread.
#[derive(Debug, Clone)]
pub struct PatynaPreparedScene {
    pub palette: PatynaPalette,
    pub seed: u32,
    sky_layer: Vec<[u8; 4]>,
    rock_layer: Vec<[u8; 4]>,
    stars: Vec<PatynaStar>,
    clouds: Vec<PatynaCloud>,
    windows: Vec<PatynaWindow>,
}

impl PatynaPreparedScene {
    pub fn new(hour: f64, seed: u32) -> Self {
        let pal = patyna_palette(hour);
        let w = PATYNA_FULL_W;
        let h = PATYNA_FULL_H;

        let mut sky_layer = vec![rgb_to_bgra(PATYNA_UI_BASE, 255); w * PATYNA_SKY_H];
        let mut rock_layer = vec![[0u8; 4]; w * h];

        let deep = mix_rgb(PATYNA_UI_BASE, [0, 0, 0], 0.24);
        let mid_cliff = mix_rgb(PATYNA_UI_SURFACE, pal.mt[2], 0.42);
        let leftcol = [
            PATYNA_UI_BASE,
            PATYNA_UI_SURFACE,
            mix_rgb(PATYNA_UI_SURFACE, pal.mt[0], 0.49),
            mix_rgb(PATYNA_UI_SURFACE, pal.mt[0], 0.81),
        ];

        // 1. Unified 800x220 sky with anchored 4x4 Bayer dithering + striped sun / crescent moon
        for y in 0..PATYNA_SKY_H {
            let row = y * w;
            let yf = y as f64;
            for x in 0..w {
                if y > 83 && x > 180 && x < w - 180 {
                    continue;
                }
                let xf = x as f64;
                let t = bayer_noise(x as i32, y as i32);
                let d = ((xf - pal.halo_x) * 0.44).hypot(yf - pal.sy as f64);
                let k = 7.6 - d * 0.068 + (xf * 0.029 + yf * 0.082).sin() * 0.15;
                let side = (1.0 - xf / 110.0).max(0.0)
                    * 2.45
                    * ((yf + 15.0) / 65.0).clamp(0.0, 1.0)
                    * ((210.0 - yf) / 110.0).clamp(0.0, 1.0);
                let mut p = k
                    .max(side)
                    .max(3.8 - (xf - 799.0).abs() / 57.0 - (yf - 73.0).abs() / 40.0);
                p -= ((415.0 - xf) / 84.0).clamp(0.0, 1.0)
                    * ((xf - 92.0) / 40.0).clamp(0.0, 1.0)
                    * 1.4;
                let mut rgb = if x < 180 {
                    // Do not quantize the sky with the same Bayer threshold as the foreground mask.
                    let grain = bayer_noise(y as i32, x as i32 + 1) - 0.5;
                    let tone = (p + grain * 0.42).clamp(0.0, 3.0);
                    let low = (tone as usize).min(2);
                    mix_rgb(leftcol[low], leftcol[low + 1], tone - low as f64)
                } else {
                    pal.sky[((p + t).floor() as i32).clamp(0, 8) as usize]
                };

                let dist = ((x as i32 - pal.sx) as f64).hypot((y as i32 - pal.sy) as f64);
                if dist <= pal.rx {
                    if pal.sun {
                        let dy = y as i32 - pal.sy;
                        if dy != 7 && dy != 12 && dy != 16 {
                            rgb = if dist > pal.rx - 0.8 {
                                pal.sky[8]
                            } else {
                                pal.sky[9]
                            };
                        }
                    } else if ((x as i32 - pal.sx - 6) as f64).hypot((y as i32 - pal.sy + 4) as f64)
                        > 12.5
                    {
                        rgb = pal.sky[9];
                    }
                }
                sky_layer[row + x] = rgb_to_bgra(rgb, 255);
            }
        }

        // 2. Seeded stars (independent LCG matching reference `st = 101; st * 16807`)
        let mut stars = Vec::new();
        if pal.night > 0.0 {
            let mut st: u32 = 101u32.wrapping_add(seed.wrapping_sub(PATYNA_DEFAULT_SEED));
            let mut next_star = || {
                st = st.wrapping_mul(16_807);
                (st as f64) / 4_294_967_296.0
            };
            for i in 0..226usize {
                let x_ref = (next_star() * 465.0 + 335.0).floor() as i32;
                let y_ref = (2.0 + next_star() * 65.0).floor() as i32;
                let brightness = next_star();
                if ((x_ref - pal.sx) as f64).hypot((y_ref - pal.sy) as f64) < 21.0 {
                    continue;
                }
                stars.push(PatynaStar {
                    x: x_ref,
                    y: y_ref,
                    brightness,
                    idx: i,
                });
            }
        }

        // 3. Seeded clouds (two drift depths)
        let mut rng = Lcg::new(seed);
        let mut clouds = Vec::with_capacity(57);
        for i in 0..57usize {
            let x = (rng.next_f64() * 810.0).floor();
            let y = (4.0 + rng.next_f64() * 65.0).floor() as i32;
            let cw = (8.0 + rng.next_f64() * 48.0).floor() as usize;
            let opacity = 0.45 + rng.next_f64() * 0.39;
            let mut heights = Vec::with_capacity(cw);
            for j in 0..cw {
                let ch = if rng.next_f64() > 0.085 {
                    1 + (3.0
                        * (j as f64 * 0.13).sin().abs()
                        * ((j as f64 / cw as f64) * std::f64::consts::PI).sin())
                    .floor() as i32
                } else {
                    0
                };
                heights.push(ch);
            }
            clouds.push(PatynaCloud {
                x,
                y,
                w: cw,
                idx: i,
                heights,
                opacity,
            });
        }

        // 4. Layered mountains + sun-lit slope highlights + pines across all 800 columns
        let mountains: [&[(f64, f64)]; 4] = [
            &[
                (0.0, 70.0),
                (45.0, 86.0),
                (235.0, 52.0),
                (312.0, 35.0),
                (350.0, 47.0),
                (397.0, 22.0),
                (407.0, 32.0),
                (432.0, 13.0),
                (464.0, 41.0),
                (489.0, 27.0),
                (504.0, 34.0),
                (527.0, 25.0),
                (545.0, 42.0),
                (568.0, 58.0),
                (597.0, 48.0),
                (628.0, 26.0),
                (651.0, 39.0),
                (681.0, 21.0),
                (726.0, 42.0),
                (773.0, 58.0),
                (800.0, 43.0),
            ],
            &[
                (0.0, 74.0),
                (50.0, 104.0),
                (183.0, 44.0),
                (277.0, 35.0),
                (329.0, 60.0),
                (389.0, 38.0),
                (416.0, 51.0),
                (456.0, 31.0),
                (520.0, 59.0),
                (556.0, 67.0),
                (583.0, 61.0),
                (613.0, 49.0),
                (647.0, 54.0),
                (699.0, 28.0),
                (731.0, 45.0),
                (750.0, 67.0),
                (775.0, 49.0),
                (800.0, 81.0),
            ],
            &[
                (0.0, 83.0),
                (40.0, 125.0),
                (205.0, 85.0),
                (313.0, 53.0),
                (360.0, 32.0),
                (433.0, 65.0),
                (466.0, 42.0),
                (515.0, 68.0),
                (569.0, 82.0),
                (606.0, 69.0),
                (661.0, 39.0),
                (718.0, 55.0),
                (739.0, 68.0),
                (757.0, 100.0),
                (774.0, 87.0),
                (799.0, 93.0),
                (800.0, 91.0),
            ],
            &[
                (0.0, 100.0),
                (45.0, 150.0),
                (198.0, 77.0),
                (322.0, 56.0),
                (374.0, 78.0),
                (446.0, 62.0),
                (555.0, 98.0),
                (590.0, 86.0),
                (637.0, 65.0),
                (693.0, 49.0),
                (750.0, 70.0),
                (774.0, 137.0),
                (800.0, 102.0),
            ],
        ];
        let lit_cols = [pal.sky[5], pal.sky[3], pal.mt[1], pal.mt[2]];
        let mut windows = Vec::new();
        {
            let mut rock_canvas = PixelCanvas::new(&mut rock_layer, w, h, 0);
            for (m, nodes) in mountains.iter().enumerate() {
                let col = pal.mt[m];
                let lit = lit_cols[m];
                let mut j = 0.0f64;
                for x_ref in 0..w {
                    j = 0.8 * j + (rng.next_f64() - 0.5) * 2.5;
                    let base = ridge_y(nodes, x_ref as f64);
                    let mh = (base
                        + j
                        + (x_ref as f64 * 0.54).sin()
                        + 2.0 * (x_ref as f64 * 0.25 + m as f64).sin())
                    .floor();
                    let slope = base - ridge_y(nodes, (x_ref as i32 - 1) as f64);
                    let grain = rng.next_f64();

                    rock_canvas.fill_local(x_ref as f64, mh, 1.0, 220.0 - mh, col, 1.0);
                    if ((x_ref as i32) < pal.sx && slope > 0.0)
                        || ((x_ref as i32) > pal.sx && slope < 0.0)
                    {
                        let l = ((2.0 + (x_ref as f64 * 0.3).sin() * 2.0 + grain * 3.0)
                            * slope.abs().min(1.2))
                        .floor() as i32;
                        for dy in 0..l {
                            let yy = mh as i32 + dy;
                            if bayer_noise(x_ref as i32, yy)
                                > 0.1 + (dy as f64 / l.max(1) as f64) * 0.72
                            {
                                rock_canvas.fill_local(x_ref as f64, yy as f64, 1.0, 1.0, lit, 1.0);
                            }
                        }
                    }
                    if m >= 2 && rng.next_f64() > 0.47 {
                        let th = 3.0
                            + (rng.next_f64().powi(2) * if m == 3 { 15.0 } else { 9.0 }).floor();
                        rock_canvas.draw_pine(&mut rng, x_ref as f64, mh + 1.0, th, col);
                    }
                }
            }

            // 5. Three crenellated fortresses (header, west margin, east margin)
            let tower_heights = [16.0, 23.0, 33.0, 18.0, 14.0];
            let tower_widths = [6.0, 8.0, 10.0, 6.0, 5.0];
            for (fx, fy, fs) in [
                (675.0, 58.0, 0.93),
                (18.0, 107.0, 1.23),
                (772.0, 134.0, 1.05),
            ] {
                for i in 0..5 {
                    rock_canvas.draw_tower(
                        &mut rng,
                        &pal,
                        &mut windows,
                        TowerSpec {
                            x_ref: fx + (i as f64 - 2.0) * 9.0 * fs,
                            y: fy,
                            height: (tower_heights[i] * fs).floor(),
                            width: (tower_widths[i] * fs).floor(),
                            col: pal.mt[3],
                            with_flag: true,
                        },
                    );
                }
            }

            // The Builds panel can expose more than the Tier List's narrow gutters.
            // Extend both slopes without advancing the seed for the original trees and bridges.
            let mut inner_rng = Lcg::new(seed ^ 0x57AC_E812);
            for x in 0..w {
                if x > 180 && x < w - 180 {
                    continue;
                }
                let q = x.min(w - x) as f64;
                let rng = if q > 57.0 { &mut inner_rng } else { &mut rng };
                let mut top = 110.0
                    + q * 0.45
                    + (q * 0.29).sin() * 7.0
                    + if x > w / 2 { 17.0 } else { 0.0 }
                    + (rng.next_f64() * 6.0).floor();
                if q < 6.0 {
                    top -= 20.0;
                }
                let top_i = (top.floor() as usize).min(h - 1);
                let span = (h - top_i).max(1) as f64;
                for y in top_i..h {
                    let frac = (y - top_i) as f64 / span;
                    let rgb = if frac < 0.4 {
                        mix_rgb(PATYNA_UI_BASE, mid_cliff, frac / 0.4)
                    } else {
                        mix_rgb(mid_cliff, deep, (frac - 0.4) / 0.6)
                    };
                    rock_canvas.buf[y * w + x] = rgb_to_bgra(rgb, 255);
                }
                if rng.next_f64() > 0.48 {
                    let ph = 9.0 + rng.next_f64() * 24.0;
                    rock_canvas.draw_pine(rng, x as f64, top + 4.0, ph, PATYNA_UI_BASE);
                }
                if rng.next_f64() > 0.64 {
                    let bar_h = rng.next_f64() * 54.0;
                    rock_canvas.fill_local(x as f64, top + 7.0, 1.0, bar_h, PATYNA_UI_SURFACE, 1.0);
                }
                if rng.next_f64() > 0.63 {
                    let py = 213.0 + (q * 0.08).sin() * 33.0 + q * 0.6;
                    let ph = 34.0 + rng.next_f64() * 46.0;
                    rock_canvas.draw_pine(rng, x as f64, py, ph, pal.mt[3]);
                }
                if rng.next_f64() > 0.64 {
                    let py = 293.0 + q * 0.87;
                    let ph = 60.0 + rng.next_f64() * 63.0;
                    rock_canvas.draw_pine(rng, x as f64, py, ph, deep);
                }
            }

            // 7. Left & right hanging bridges + watchtowers
            for edge in [false, true] {
                let (xx, yy) = if edge { (789.0, 202.0) } else { (11.0, 192.0) };
                for a in -12..55i32 {
                    let bx = xx + if edge { -a as f64 } else { a as f64 };
                    let by = yy
                        + (13.0 * (((a + 11) as f64 / 60.0) * std::f64::consts::PI).sin()).floor();
                    rock_canvas.fill_local(bx, by, 1.0, 3.0, PATYNA_UI_BASE, 1.0);
                    if a % 6 == 0 {
                        rock_canvas.fill_local(bx, by - 4.0, 1.0, 7.0, PATYNA_UI_BASE, 1.0);
                    }
                    rock_canvas.fill_local(bx, by - 5.0, 1.0, 1.0, pal.mt[3], 1.0);
                }
                rock_canvas.draw_tower(
                    &mut rng,
                    &pal,
                    &mut windows,
                    TowerSpec {
                        x_ref: xx,
                        y: yy + 45.0,
                        height: 60.0,
                        width: 10.0,
                        col: PATYNA_UI_BASE,
                        with_flag: true,
                    },
                );
                for q in 0..7 {
                    let pillar_h = 52.0 + rng.next_f64() * 24.0;
                    rock_canvas.fill_local(
                        xx + q as f64 - 4.0,
                        yy,
                        1.0,
                        pillar_h,
                        PATYNA_UI_BASE,
                        1.0,
                    );
                }
            }

            // 8. Side forest ambient flecks
            for _ in 0..250 {
                let fx = (rng.next_f64() * 800.0).floor() as usize;
                let fy = (rng.next_f64() * 340.0).floor() as usize;
                if (fx > 56 && fx < 744) || fy < 130 {
                    continue;
                }
                rock_canvas.fill_local(fx as f64, fy as f64, 1.0, 1.0, pal.mt[2], 1.0);
            }
        }

        // Blend the header mask into the valley mask below the animated strip.
        // Fade to the UI base before the edge of the painted terrain, even when uncovered.
        let base_px = rgb_to_bgra(PATYNA_UI_BASE, 255);
        for y in 0..h {
            let row = y * w;
            let yf = y as f64;
            let valley = smoothstep((yf - PATYNA_ANIM_H as f64) / 72.0);
            let west = smoothstep((yf - 42.0) / 112.0);
            for x in 0..w {
                let edge = x.min(w - x);
                if edge >= 180 && y >= PATYNA_SKY_H {
                    rock_layer[row + x] = base_px;
                    continue;
                }
                let xf = x as f64;
                let n = bayer_noise(x as i32, y as i32);
                let d = if x < 172 {
                    smoothstep((xf - 16.0 - 8.0 * (yf * 0.054).sin()) / 106.0)
                } else {
                    ((435.0 - xf) / 134.0).clamp(0.0, 1.0) + 0.048 * (yf * 0.08 + xf * 0.01).sin()
                };
                let header = if x < 435 { d - 0.008 } else { 0.0 };
                let side = smoothstep((edge as f64 - 42.0) / 128.0);
                // Stagger the western reveal so a whole Bayer row never appears at once.
                let blend = if x < 180 {
                    west * (1.0 - side) + valley * side
                } else {
                    valley
                };
                let fade = header + blend * (side - header);
                if n < fade.max((yf - 143.0) / 235.0) {
                    rock_layer[row + x] = base_px;
                }
            }
        }

        Self {
            palette: pal,
            seed,
            sky_layer,
            rock_layer,
            stars,
            clouds,
            windows,
        }
    }

    /// Returns `(y_local, left_local_inclusive, right_local_exclusive)` for lake row `j in 0..18`
    /// in the `448x72` header coordinate space.
    pub fn lake_row_bounds(&self, row_j: usize) -> (usize, usize, usize) {
        let j = row_j.min(PATYNA_LAKE_ROWS - 1);
        let y = (PATYNA_WATERLINE as usize) + j;
        let half = 66.0 - (j as f64) * 2.46 + ((j as f64) * 3.35).sin() * 4.0;
        let left_ref = (PATYNA_LAKE_MID - half).floor() as i32;
        let span = (half * 2.0).floor() as i32;
        let left = (left_ref - PATYNA_X_OFFSET).clamp(0, PATYNA_HEADER_LOGICAL_W as i32) as usize;
        let right =
            (left_ref + span - PATYNA_X_OFFSET).clamp(0, PATYNA_HEADER_LOGICAL_W as i32) as usize;
        (y, left, right)
    }

    /// Number of header fortress windows currently lit at this civil hour.
    pub fn lit_header_window_count(&self) -> usize {
        self.windows
            .iter()
            .filter(|win| {
                win.x >= PATYNA_X_OFFSET
                    && win.y >= PATYNA_Y_OFFSET
                    && win.y < PATYNA_Y_OFFSET + PATYNA_HEADER_LOGICAL_H as i32
                    && smoothstep((self.palette.window_level - 0.79 * win.threshold) / 0.21) > 0.0
            })
            .count()
    }

    /// Total seeded windows in the header fortress.
    pub fn total_header_window_count(&self) -> usize {
        self.windows
            .iter()
            .filter(|win| {
                win.x >= PATYNA_X_OFFSET
                    && win.y >= PATYNA_Y_OFFSET
                    && win.y < PATYNA_Y_OFFSET + PATYNA_HEADER_LOGICAL_H as i32
            })
            .count()
    }

    /// Number of windows currently lit across all 5 fortresses & watchtowers.
    pub fn lit_all_window_count(&self) -> usize {
        self.windows
            .iter()
            .filter(|win| {
                smoothstep((self.palette.window_level - 0.79 * win.threshold) / 0.21) > 0.0
            })
            .count()
    }

    /// Shared animated composer for any rectangular sub-window `(x_off, y_off, w, h)` of the
    /// unified `800x382` canvas (used by both the `480x82` live strip and the `448x72` header API).
    fn compose_region(
        &self,
        x_off: usize,
        y_off: usize,
        w: usize,
        h: usize,
        motion_secs: f64,
        effects: PatynaEffects,
    ) -> Vec<[u8; 4]> {
        let pal = &self.palette;
        let t = motion_secs;
        let base_px = rgb_to_bgra(PATYNA_UI_BASE, 255);
        let mut frame = vec![base_px; w * h];

        // 0. Base sky slice
        for ly in 0..h {
            let gy = y_off + ly;
            if gy >= PATYNA_SKY_H {
                break;
            }
            let src_start = gy * PATYNA_FULL_W + x_off;
            let dst_start = ly * w;
            frame[dst_start..dst_start + w]
                .copy_from_slice(&self.sky_layer[src_start..src_start + w]);
        }

        let x_off_i = x_off as i32;
        let y_off_i = y_off as i32;

        // 1. Twinkling stars (behind mountains, masked from moon)
        if effects.stars && pal.night > 0.0 {
            let mut canvas = PixelCanvas::new(&mut frame, w, h, x_off_i);
            for st in &self.stars {
                let lx = st.x - x_off_i;
                let ly = st.y - y_off_i;
                if lx < 0 || lx >= w as i32 || ly < 0 || ly >= h as i32 {
                    continue;
                }
                let a = pal.night
                    * (0.32 + st.brightness * 0.68)
                    * (0.72
                        + 0.24
                            * (t * (0.72 + (st.idx % 11) as f64 * 0.097) + st.idx as f64 * 2.7)
                                .sin());
                if a <= 0.0 {
                    continue;
                }
                let idx = ly as usize * w + lx as usize;
                blend_bgra_u8(&mut canvas.buf[idx], [0xED, 0xFF, 0xEE], a);
                if st.brightness > 0.951 {
                    let cross_a = a * 0.65;
                    canvas.fill_local(
                        (lx - 1) as f64,
                        ly as f64,
                        3.0,
                        1.0,
                        [0xB1, 0xF7, 0xE3],
                        cross_a,
                    );
                    canvas.fill_local(
                        lx as f64,
                        (ly - 2) as f64,
                        1.0,
                        5.0,
                        [0xB1, 0xF7, 0xE3],
                        cross_a,
                    );
                }
            }
        }

        // 2. Two-depth drifting clouds (pass behind ridges)
        if effects.clouds {
            let mut canvas = PixelCanvas::new(&mut frame, w, h, x_off_i);
            for cl in &self.clouds {
                let speed = if cl.idx % 2 == 1 { 0.76 } else { 1.55 };
                let cx = ((cl.x + 65.0 + t * speed).rem_euclid(880.0)) - 65.0;
                if cx + (cl.w as f64) < 325.0_f64.max(x_off as f64) {
                    continue;
                }
                let alpha = cl.opacity
                    * (1.0 - 0.64 * pal.night)
                    * ((((cx + cl.w as f64 * 0.5 - pal.sx as f64).abs() - pal.rx) / 25.0)
                        .clamp(0.0, 1.0));
                if alpha <= 0.002 {
                    continue;
                }
                let warmth =
                    0.31 + 0.47 * (1.0 - ((cx - pal.sx as f64).abs() / 180.0).clamp(0.0, 1.0));
                let col = mix_rgb(pal.sky[2], pal.sky[8], warmth);
                let cy_local = cl.y - y_off_i;
                for (j, &ch) in cl.heights.iter().enumerate() {
                    if ch > 0 {
                        canvas.fill_ref(
                            cx + j as f64,
                            (cy_local - ch) as f64,
                            1.0,
                            ch as f64,
                            col,
                            alpha,
                        );
                    }
                }
                canvas.fill_ref(
                    cx - 5.0,
                    (cy_local + 2) as f64,
                    cl.w as f64 * 0.56,
                    1.0,
                    col,
                    alpha,
                );
            }
        }

        // 3. Periodic daylight bird flock (seconds 3..15 of 46 s cycle, night < 0.15)
        if effects.birds
            && pal.sun
            && pal.night < 0.15
            && let Some(f) = patyna_flight_progress(t)
        {
            let alpha =
                smoothstep(f * 8.0) * smoothstep((1.0 - f) * 8.0) * (1.0 - pal.night / 0.15);
            if alpha > 0.002 {
                const FLOCK: [(usize, f64, f64, i32); 4] = [
                    (0, 0.0, 0.0, 4),
                    (1, -10.0, 5.0, 3),
                    (2, -19.0, 2.0, 3),
                    (3, -29.0, 7.0, 2),
                ];
                let mut canvas = PixelCanvas::new(&mut frame, w, h, x_off_i);
                for &(i, dx, dy, size) in &FLOCK {
                    let bx = 430.0 + f * 272.0 + dx;
                    let by = (19.0 + dy + 4.0 * (f * std::f64::consts::TAU + i as f64 * 0.5).sin()
                        - 6.0 * (f * std::f64::consts::PI).sin())
                        - y_off as f64;
                    let wing = (9.0 * t + i as f64 * 1.6).sin();
                    canvas.fill_ref(bx, by, 2.0, 1.0, pal.mt[3], alpha);
                    for j in 1..=size {
                        let level = by - (j as f64) * (0.21 + wing * 0.54);
                        canvas.fill_ref(bx - j as f64, level, 1.0, 1.0, pal.mt[3], alpha);
                        canvas.fill_ref(bx + j as f64 + 1.0, level, 1.0, 1.0, pal.mt[3], alpha);
                    }
                }
            }
        }

        // Composite opaque terrain / pines / fortresses / Bayer fades over sky, stars, clouds, birds
        for ly in 0..h {
            let gy = y_off + ly;
            if gy >= PATYNA_FULL_H {
                break;
            }
            let src_row = gy * PATYNA_FULL_W + x_off;
            let dst_row = ly * w;
            for lx in 0..w {
                let src = self.rock_layer[src_row + lx];
                if src[3] != 0 {
                    frame[dst_row + lx] = src;
                }
            }
        }

        // 4. Tapering 18-row lake (`y_ref = 59..77`) with mirrored ridge, ripples & sun/moon gleam
        let base_water = mix_rgb(pal.mt[1], pal.sky[5], 0.47);
        let gleam = mix_rgb(pal.sky[8], pal.sky[9], 0.5);
        let horizon_fade = smoothstep((70.0 - pal.sy as f64) / 32.0);
        for j in 0..PATYNA_LAKE_ROWS {
            let y_ref = PATYNA_WATERLINE_REF + j as i32;
            let ly_i = y_ref - y_off_i;
            if ly_i < 0 || ly_i >= h as i32 {
                continue;
            }
            let ly = ly_i as usize;
            let half = 66.0 - (j as f64) * 2.46 + ((j as f64) * 3.35).sin() * 4.0;
            let left_ref_i = (PATYNA_LAKE_MID - half).floor() as i32;
            let span = (half * 2.0).floor() as i32;
            let left = (left_ref_i - x_off_i).clamp(0, w as i32) as usize;
            let right = (left_ref_i + span - x_off_i).clamp(0, w as i32) as usize;
            if left >= right {
                continue;
            }

            let mirror_y = (58usize).saturating_sub(j);
            let offset = if effects.water {
                (t * 1.4 + j as f64 * 2.8).sin() * 2.4
            } else {
                0.0
            };
            let offset_px = offset.floor() as i32;
            let row_base = ly * w;
            let mirror_row = mirror_y * PATYNA_FULL_W;
            let base_bgra = rgb_to_bgra(base_water, 255);
            for lx in left..right {
                frame[row_base + lx] = base_bgra;
                let gx = (lx as i32 + x_off_i) + offset_px;
                if gx >= 0 && (gx as usize) < PATYNA_FULL_W {
                    let m_px = self.rock_layer[mirror_row + gx as usize];
                    if m_px[3] != 0 {
                        blend_bgra_u8(&mut frame[row_base + lx], [m_px[2], m_px[1], m_px[0]], 0.53);
                    }
                }
            }

            if !effects.water {
                continue;
            }

            let left_ref = (left as i32 + x_off_i) as f64;
            let right_ref = (right as i32 + x_off_i) as f64;
            let axis = pal.sx as f64 + (t * 1.8 + j as f64 * 4.7).sin() * (1.7 + j as f64 * 0.17);
            for k in 0..6 {
                let kf = k as f64;
                let gx = axis
                    + (kf - 2.5) * (2.0 + j as f64 * 0.24)
                    + 5.0 * (t * 0.84 + j as f64 * 3.0 + kf * 7.0).sin();
                let gw = 2.0 + 5.0 * (0.5 + 0.5 * (j as f64 * 2.2 + kf * 5.0 + t * 1.41).cos());
                if gx <= left_ref || gx + gw >= right_ref {
                    continue;
                }
                let ga = (0.16 + 0.6 * (1.0 - (kf - 2.5).abs() / 3.0))
                    * (0.55 + 0.45 * (t * 1.9 + j as f64 * 2.0 + kf).sin())
                    * (1.0 - j as f64 / 24.0)
                    * horizon_fade;
                if ga > 0.002 {
                    let sx0 = (gx.floor() as i32 - x_off_i).max(left as i32) as usize;
                    let sx1 = ((gx.floor() as i32 + gw.ceil() as i32) - x_off_i).min(right as i32)
                        as usize;
                    for xx in sx0..sx1 {
                        blend_bgra_u8(&mut frame[row_base + xx], gleam, ga);
                    }
                }
            }
            let shim_x = PATYNA_LAKE_MID + ((j as f64) * 21.0).sin() * half * 0.72 + offset;
            let sx0 = (shim_x.floor() as i32 - x_off_i).max(left as i32) as usize;
            let sx1 = ((shim_x.floor() as i32 + 5) - x_off_i).min(right as i32) as usize;
            for xx in sx0..sx1 {
                blend_bgra_u8(&mut frame[row_base + xx], pal.sky[7], 0.21);
            }
        }

        // 5. Staggered tower window lights inside this region
        if effects.windows && pal.window_level > 0.0 {
            let mut canvas = PixelCanvas::new(&mut frame, w, h, x_off_i);
            for win in &self.windows {
                let lx = win.x - x_off_i;
                let ly = win.y - y_off_i;
                if lx < -2 || lx > w as i32 + 1 || ly < -2 || ly > h as i32 + 1 {
                    continue;
                }
                let a = smoothstep((pal.window_level - 0.79 * win.threshold) / 0.21);
                if a <= 0.0 {
                    continue;
                }
                canvas.fill_local(
                    (lx - 1) as f64,
                    (ly - 1) as f64,
                    3.0,
                    4.0,
                    [0xFF, 0xB4, 0x51],
                    0.11 * a,
                );
                let core_rgb = if win.threshold > 0.55 {
                    [0xFF, 0xCD, 0x87]
                } else {
                    [0xFF, 0xAF, 0x55]
                };
                canvas.fill_local(lx as f64, ly as f64, 1.0, 2.0, core_rgb, 0.96 * a);
            }
        }

        // 6. Forest fireflies in header treeline (`i = 0..20`, open water kept clear)
        if effects.fireflies && pal.night > 0.08 {
            let night_gain = smoothstep((pal.night - 0.08) / 0.65);
            let mut canvas = PixelCanvas::new(&mut frame, w, h, x_off_i);
            for i in 0..20usize {
                let bx = 415.0 + ((i * 79) % 323) as f64;
                let by = 47.0 + ((i * 23) % 24) as f64;
                let px = bx
                    + 4.0 * (0.61 * t + 1.23 * i as f64).sin()
                    + 2.0 * (t * 0.82 + i as f64 * 4.0).cos();
                let py = by
                    + 3.1 * (t * 0.83 + i as f64 * 3.0).cos()
                    + 1.2 * (t * 1.05 + i as f64).sin();
                if px > 493.0 && px < 640.0 {
                    continue;
                }
                let pulse = smoothstep(
                    ((t * (0.54 + (i % 7) as f64 * 0.115) + i as f64 * 7.7).sin() + 0.28) / 1.28,
                );
                let a = night_gain * pulse;
                if a <= 0.002 {
                    continue;
                }
                let py_local = py - y_off as f64;
                canvas.fill_ref(
                    px - 2.0,
                    py_local - 2.0,
                    5.0,
                    5.0,
                    [0xA7, 0xFF, 0x71],
                    0.07 * a,
                );
                canvas.fill_ref(
                    px - 1.0,
                    py_local - 1.0,
                    3.0,
                    3.0,
                    [0x9B, 0xFF, 0x83],
                    0.23 * a,
                );
                canvas.fill_ref(px, py_local, 1.0, 1.0, [0xED, 0xFF, 0xAD], 0.96 * a);
            }
        }

        frame
    }

    /// Renders the minute-cached full `800x382` Patyna landscape (sky, mountains, all 3 fortresses,
    /// both hanging bridges, side pine woods, Bayer fades and civil-time tower lights on all 5
    /// towers) upscaled 2x nearest-neighbor to `1600x764` BGRA with a smooth bottom 12% alpha fade.
    pub fn render_full_backdrop_bgra(&self, effects: PatynaEffects) -> RgbaImage {
        let w = PATYNA_FULL_W;
        let h = PATYNA_FULL_H;
        let pal = &self.palette;
        let base_px = rgb_to_bgra(PATYNA_UI_BASE, 255);
        let mut frame = vec![base_px; w * h];

        frame[..w * PATYNA_SKY_H].copy_from_slice(&self.sky_layer);
        for (dst, &src) in frame.iter_mut().zip(self.rock_layer.iter()) {
            if src[3] != 0 {
                *dst = src;
            }
        }

        if effects.windows && pal.window_level > 0.0 {
            let mut canvas = PixelCanvas::new(&mut frame, w, h, 0);
            for win in &self.windows {
                let a = smoothstep((pal.window_level - 0.79 * win.threshold) / 0.21);
                if a <= 0.0 {
                    continue;
                }
                canvas.fill_local(
                    (win.x - 1) as f64,
                    (win.y - 1) as f64,
                    3.0,
                    4.0,
                    [0xFF, 0xB4, 0x51],
                    0.11 * a,
                );
                let core_rgb = if win.threshold > 0.55 {
                    [0xFF, 0xCD, 0x87]
                } else {
                    [0xFF, 0xAF, 0x55]
                };
                canvas.fill_local(win.x as f64, win.y as f64, 1.0, 2.0, core_rgb, 0.96 * a);
            }
        }

        let mut out = RgbaImage::new((w * 2) as u32, (h * 2) as u32);
        let raw = out.as_mut();
        let stride = w * 2 * 4;
        let fade_start = (h as f64 * 0.88).floor() as usize;
        let fade_span = (h - fade_start).max(1) as f64;
        for y in 0..h {
            let src_row = y * w;
            let dst_row0 = (y * 2) * stride;
            let dst_row1 = dst_row0 + stride;
            let row_alpha = if y >= fade_start {
                ((1.0 - (y - fade_start) as f64 / fade_span).clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                255
            };
            for x in 0..w {
                let mut px = frame[src_row + x];
                px[3] = row_alpha;
                let dx = x * 8;
                raw[dst_row0 + dx..dst_row0 + dx + 4].copy_from_slice(&px);
                raw[dst_row0 + dx + 4..dst_row0 + dx + 8].copy_from_slice(&px);
                raw[dst_row1 + dx..dst_row1 + dx + 4].copy_from_slice(&px);
                raw[dst_row1 + dx + 4..dst_row1 + dx + 8].copy_from_slice(&px);
            }
        }
        out
    }

    pub fn build_full_backdrop_image(&self, effects: PatynaEffects) -> Arc<RenderImage> {
        let img = self.render_full_backdrop_bgra(effects);
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    }

    /// Composites the live animated top strip (`x = 320..800, y = 0..82`) into a `960x164` BGRA
    /// image that overlays `render_full_backdrop_bgra` seamlessly with zero edge discontinuity.
    pub fn compose_anim_strip_into_bgra(
        &self,
        motion_secs: f64,
        effects: PatynaEffects,
        out: &mut RgbaImage,
    ) {
        let w = PATYNA_ANIM_W;
        let h = PATYNA_ANIM_H;
        debug_assert_eq!(out.dimensions(), ((w * 2) as u32, (h * 2) as u32));

        let frame = self.compose_region(PATYNA_ANIM_X, 0, w, h, motion_secs, effects);
        let raw = out.as_mut();
        let stride = w * 2 * 4;
        for y in 0..h {
            let src_row = y * w;
            let dst_row0 = (y * 2) * stride;
            let dst_row1 = dst_row0 + stride;
            for x in 0..w {
                let px = frame[src_row + x];
                let dx = x * 8;
                raw[dst_row0 + dx..dst_row0 + dx + 4].copy_from_slice(&px);
                raw[dst_row0 + dx + 4..dst_row0 + dx + 8].copy_from_slice(&px);
                raw[dst_row1 + dx..dst_row1 + dx + 4].copy_from_slice(&px);
                raw[dst_row1 + dx + 4..dst_row1 + dx + 8].copy_from_slice(&px);
            }
        }
    }

    pub fn compose_anim_strip_bgra(&self, motion_secs: f64, effects: PatynaEffects) -> RgbaImage {
        let mut out = RgbaImage::new((PATYNA_ANIM_W * 2) as u32, (PATYNA_ANIM_H * 2) as u32);
        self.compose_anim_strip_into_bgra(motion_secs, effects, &mut out);
        out
    }

    pub fn build_anim_strip_image(
        &self,
        motion_secs: f64,
        effects: PatynaEffects,
    ) -> Arc<RenderImage> {
        let img = self.compose_anim_strip_bgra(motion_secs, effects);
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    }

    /// Computes live night firefly positions (`i = 20..32`) in unified `800x382` canvas coordinates
    /// for both left (`x = 9..45`) and right (`x = 756..791`) side forests.
    pub fn side_fireflies(&self, motion_secs: f64, effects: PatynaEffects) -> Vec<ValleyFirefly> {
        if !effects.fireflies || self.palette.night <= 0.08 {
            return Vec::new();
        }
        let night_gain = smoothstep((self.palette.night - 0.08) / 0.65);
        let t = motion_secs;
        let mut out = Vec::with_capacity(12);
        for i in 20..32usize {
            let bx = if i % 2 == 1 {
                756.0 + ((i * 17) % 35) as f64
            } else {
                9.0 + ((i * 13) % 36) as f64
            };
            let by = 110.0 + ((i * 47) % 140) as f64;
            let px = bx
                + 4.0 * (0.61 * t + 1.23 * i as f64).sin()
                + 2.0 * (t * 0.82 + i as f64 * 4.0).cos();
            let py =
                by + 3.1 * (t * 0.83 + i as f64 * 3.0).cos() + 1.2 * (t * 1.05 + i as f64).sin();
            let pulse = smoothstep(
                ((t * (0.54 + (i % 7) as f64 * 0.115) + i as f64 * 7.7).sin() + 0.28) / 1.28,
            );
            let alpha = (night_gain * pulse) as f32;
            if alpha > 0.004 {
                out.push(ValleyFirefly {
                    x: px as f32,
                    y: py as f32,
                    alpha,
                });
            }
        }
        out
    }

    /// Composites the animated header into a caller-provided 896x144 BGRA `RgbaImage`.
    pub fn compose_header_into_bgra(
        &self,
        motion_secs: f64,
        effects: PatynaEffects,
        out: &mut RgbaImage,
    ) {
        let w = PATYNA_HEADER_LOGICAL_W;
        let h = PATYNA_HEADER_LOGICAL_H;
        debug_assert_eq!(out.dimensions(), ((w * 2) as u32, (h * 2) as u32));

        let frame = self.compose_region(
            PATYNA_X_OFFSET as usize,
            PATYNA_Y_OFFSET as usize,
            w,
            h,
            motion_secs,
            effects,
        );

        let raw = out.as_mut();
        let stride = w * 2 * 4;
        for y in 0..h {
            let src_row = y * w;
            let dst_row0 = (y * 2) * stride;
            let dst_row1 = dst_row0 + stride;
            for x in 0..w {
                let mut px = frame[src_row + x];
                if x < 24 {
                    px[3] = ((x as f64 / 24.0) * 255.0).round() as u8;
                }
                let dx = x * 8;
                raw[dst_row0 + dx..dst_row0 + dx + 4].copy_from_slice(&px);
                raw[dst_row0 + dx + 4..dst_row0 + dx + 8].copy_from_slice(&px);
                raw[dst_row1 + dx..dst_row1 + dx + 4].copy_from_slice(&px);
                raw[dst_row1 + dx + 4..dst_row1 + dx + 8].copy_from_slice(&px);
            }
        }
    }

    pub fn compose_header_bgra(&self, motion_secs: f64, effects: PatynaEffects) -> RgbaImage {
        let mut out = RgbaImage::new(
            (PATYNA_HEADER_LOGICAL_W * 2) as u32,
            (PATYNA_HEADER_LOGICAL_H * 2) as u32,
        );
        self.compose_header_into_bgra(motion_secs, effects, &mut out);
        out
    }

    pub fn build_header_image(&self, motion_secs: f64, effects: PatynaEffects) -> Arc<RenderImage> {
        let img = self.compose_header_bgra(motion_secs, effects);
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    }

    /// Computes live night firefly positions in logical `168x540` valley coordinates.
    pub fn valley_fireflies(
        &self,
        east: bool,
        motion_secs: f64,
        effects: PatynaEffects,
    ) -> Vec<ValleyFirefly> {
        if !effects.fireflies || self.palette.night <= 0.08 {
            return Vec::new();
        }
        let night_gain = smoothstep((self.palette.night - 0.08) / 0.65);
        let t = motion_secs;
        let mut out = Vec::with_capacity(8);
        for i in 20..36usize {
            if (i % 2 == 1) != east {
                continue;
            }
            let bx = if east {
                64.0 + ((i * 29) % 92) as f64
            } else {
                12.0 + ((i * 23) % 92) as f64
            };
            let by = 155.0 + ((i * 61) % 220) as f64;
            let px = bx
                + 4.5 * (0.61 * t + 1.23 * i as f64).sin()
                + 2.2 * (t * 0.82 + i as f64 * 4.0).cos();
            let py =
                by + 3.5 * (t * 0.83 + i as f64 * 3.0).cos() + 1.4 * (t * 1.05 + i as f64).sin();
            let pulse = smoothstep(
                ((t * (0.54 + (i % 7) as f64 * 0.115) + i as f64 * 7.7).sin() + 0.28) / 1.28,
            );
            let alpha = (night_gain * pulse) as f32;
            if alpha > 0.004 {
                out.push(ValleyFirefly {
                    x: px as f32,
                    y: py as f32,
                    alpha,
                });
            }
        }
        out
    }

    /// Renders a Patyna side valley (168x540 logical upscaled 2x nearest-neighbor to 336x1080 BGRA)
    /// featuring sky, layered mountains, crenellated fortress, hanging bridge, deep pine woods,
    /// civil-time staggered tower lights, and optional animated stars/fireflies.
    pub fn render_valley_bgra(
        &self,
        east: bool,
        motion_secs: f64,
        effects: PatynaEffects,
    ) -> RgbaImage {
        let w = PATYNA_VALLEY_LOGICAL_W;
        let h = PATYNA_VALLEY_LOGICAL_H;
        let pal = &self.palette;
        let deep = mix_rgb(PATYNA_UI_BASE, [0, 0, 0], 0.24);
        let mid_cliff = mix_rgb(PATYNA_UI_SURFACE, pal.mt[2], 0.42);
        let leftcol = [
            PATYNA_UI_BASE,
            PATYNA_UI_SURFACE,
            mix_rgb(PATYNA_UI_SURFACE, pal.mt[0], 0.49),
            mix_rgb(PATYNA_UI_SURFACE, pal.mt[0], 0.81),
        ];

        let mut frame = vec![rgb_to_bgra(PATYNA_UI_BASE, 255); w * h];
        let mut rock = vec![[0u8; 4]; w * h];

        // 1. Valley sky with anchored 4x4 Bayer dithering
        for y in 0..240usize {
            let row = y * w;
            for x in 0..w {
                let outer_dist = if east { (w - 1 - x) as f64 } else { x as f64 };
                let t = bayer_noise(x as i32, y as i32);
                let p = if east {
                    (4.2 - outer_dist / 42.0 - (y as f64 - 84.0).abs() / 68.0).max(0.0)
                } else {
                    (1.0 - outer_dist / 135.0).max(0.0)
                        * 2.75
                        * ((y as f64 + 18.0) / 70.0).clamp(0.0, 1.0)
                        * ((240.0 - y as f64) / 130.0).clamp(0.0, 1.0)
                };
                let rgb = if east {
                    pal.sky[((p + t).floor() as i32).clamp(0, 8) as usize]
                } else {
                    // Do not quantize the sky with the same Bayer threshold as the foreground mask.
                    let grain = bayer_noise(y as i32, x as i32 + 1) - 0.5;
                    let tone = (p + grain * 0.42).clamp(0.0, 3.0);
                    let low = (tone as usize).min(2);
                    mix_rgb(leftcol[low], leftcol[low + 1], tone - low as f64)
                };
                frame[row + x] = rgb_to_bgra(rgb, 255);
            }
        }

        // 2. Valley stars (behind ridges)
        if effects.stars && pal.night > 0.0 {
            let mut st: u32 = (if east { 317u32 } else { 193u32 })
                .wrapping_add(self.seed.wrapping_sub(PATYNA_DEFAULT_SEED));
            for i in 0..48usize {
                st = st.wrapping_mul(16_807);
                let sx = ((st as f64 / 4_294_967_296.0) * w as f64).floor() as i32;
                st = st.wrapping_mul(16_807);
                let sy = (4.0f64 + (st as f64 / 4_294_967_296.0) * 124.0).floor() as i32;
                st = st.wrapping_mul(16_807);
                let b = st as f64 / 4_294_967_296.0;
                let a = pal.night
                    * (0.30 + b * 0.65)
                    * (0.72
                        + 0.24
                            * (motion_secs * (0.72 + (i % 11) as f64 * 0.097) + i as f64 * 2.7)
                                .sin());
                if sx >= 0 && (sx as usize) < w && sy >= 0 && (sy as usize) < h {
                    blend_bgra_u8(
                        &mut frame[sy as usize * w + sx as usize],
                        [0xED, 0xFF, 0xEE],
                        a,
                    );
                }
            }
        }

        // 3. Layered ridges
        let mut rng = Lcg::new(self.seed ^ if east { 0x9E37_79B9 } else { 0x517C_C1B7 });
        let ridges_west: [&[(f64, f64)]; 4] = [
            &[(0.0, 74.0), (54.0, 96.0), (118.0, 72.0), (168.0, 88.0)],
            &[(0.0, 84.0), (48.0, 114.0), (112.0, 92.0), (168.0, 112.0)],
            &[(0.0, 96.0), (58.0, 134.0), (124.0, 114.0), (168.0, 138.0)],
            &[(0.0, 116.0), (62.0, 162.0), (132.0, 140.0), (168.0, 166.0)],
        ];
        let ridges_east: [&[(f64, f64)]; 4] = [
            &[(0.0, 86.0), (56.0, 68.0), (114.0, 90.0), (168.0, 62.0)],
            &[(0.0, 110.0), (60.0, 88.0), (122.0, 118.0), (168.0, 96.0)],
            &[(0.0, 134.0), (56.0, 112.0), (116.0, 144.0), (168.0, 116.0)],
            &[(0.0, 162.0), (62.0, 136.0), (120.0, 174.0), (168.0, 132.0)],
        ];
        let ridges = if east { &ridges_east } else { &ridges_west };
        let mut valley_windows = Vec::new();
        {
            let mut rock_canvas = PixelCanvas::new(&mut rock, w, h, 0);
            for (m, nodes) in ridges.iter().enumerate() {
                let col = pal.mt[m];
                let mut j = 0.0f64;
                for x in 0..w {
                    j = 0.8 * j + (rng.next_f64() - 0.5) * 2.4;
                    let base = ridge_y(nodes, x as f64);
                    let mh = (base
                        + j
                        + (x as f64 * 0.54).sin()
                        + 2.0 * (x as f64 * 0.25 + m as f64).sin())
                    .floor();
                    rock_canvas.fill_local(x as f64, mh, 1.0, 260.0 - mh, col, 1.0);
                    if m >= 2 && rng.next_f64() > 0.45 {
                        let th = 4.0
                            + (rng.next_f64().powi(2) * if m == 3 { 18.0 } else { 10.0 }).floor();
                        rock_canvas.draw_pine(&mut rng, x as f64, mh + 1.0, th, col);
                    }
                }
            }

            // 4. Side fortress with seeded amber windows
            let (fx, fy, fs) = if east {
                (112.0, 178.0, 1.45)
            } else {
                (54.0, 152.0, 1.55)
            };
            let ths = [16.0, 23.0, 33.0, 18.0, 14.0];
            let tws = [6.0, 8.0, 10.0, 6.0, 5.0];
            for i in 0..5 {
                rock_canvas.draw_tower(
                    &mut rng,
                    pal,
                    &mut valley_windows,
                    TowerSpec {
                        x_ref: fx + (i as f64 - 2.0) * 11.0 * fs,
                        y: fy,
                        height: (ths[i] * fs).floor(),
                        width: (tws[i] * fs).floor(),
                        col: pal.mt[3],
                        with_flag: true,
                    },
                );
            }

            // 5. Forest cliffs and layered deep pines down the valley
            for x in 0..w {
                let q = if east { (w - 1 - x) as f64 } else { x as f64 };
                let mut top = 166.0
                    + q * 0.52
                    + (q * 0.16).sin() * 9.0
                    + if east { 18.0 } else { 0.0 }
                    + (rng.next_f64() * 8.0).floor();
                if q < 14.0 {
                    top -= 22.0;
                }
                let top_i = (top.floor() as usize).min(h - 1);
                let span = (h - top_i).max(1) as f64;
                for y in top_i..h {
                    let frac = (y - top_i) as f64 / span;
                    let rgb = if frac < 0.4 {
                        mix_rgb(PATYNA_UI_BASE, mid_cliff, frac / 0.4)
                    } else {
                        mix_rgb(mid_cliff, deep, (frac - 0.4) / 0.6)
                    };
                    rock_canvas.buf[y * w + x] = rgb_to_bgra(rgb, 255);
                }
                if rng.next_f64() > 0.48 {
                    let ph = 12.0 + rng.next_f64() * 32.0;
                    rock_canvas.draw_pine(&mut rng, x as f64, top + 5.0, ph, PATYNA_UI_BASE);
                }
                if rng.next_f64() > 0.64 {
                    let bar_h = rng.next_f64() * 68.0;
                    rock_canvas.fill_local(x as f64, top + 9.0, 1.0, bar_h, PATYNA_UI_SURFACE, 1.0);
                }
                if rng.next_f64() > 0.62 {
                    let py = 285.0 + (q * 0.06).sin() * 38.0 + q * 0.68;
                    let ph = 42.0 + rng.next_f64() * 58.0;
                    rock_canvas.draw_pine(&mut rng, x as f64, py, ph, pal.mt[3]);
                }
                if rng.next_f64() > 0.63 {
                    let py = 408.0 + q * 0.85;
                    let ph = 72.0 + rng.next_f64() * 78.0;
                    rock_canvas.draw_pine(&mut rng, x as f64, py, ph, deep);
                }
            }

            // 6. Hanging bridge & watchtower
            let (bx, by) = if east { (138.0, 276.0) } else { (30.0, 264.0) };
            for a in -22..118i32 {
                let x = bx + if east { -a as f64 } else { a as f64 };
                let y =
                    by + (17.0 * (((a + 22) as f64 / 132.0) * std::f64::consts::PI).sin()).floor();
                rock_canvas.fill_local(x, y, 1.0, 3.0, PATYNA_UI_BASE, 1.0);
                if a % 8 == 0 {
                    rock_canvas.fill_local(x, y - 5.0, 1.0, 9.0, PATYNA_UI_BASE, 1.0);
                }
                rock_canvas.fill_local(x, y - 6.0, 1.0, 1.0, pal.mt[3], 1.0);
            }
            rock_canvas.draw_tower(
                &mut rng,
                pal,
                &mut valley_windows,
                TowerSpec {
                    x_ref: bx,
                    y: by + 62.0,
                    height: 82.0,
                    width: 13.0,
                    col: PATYNA_UI_BASE,
                    with_flag: true,
                },
            );
            for q in 0..9 {
                let pillar_h = 64.0 + rng.next_f64() * 32.0;
                rock_canvas.fill_local(bx + q as f64 - 4.0, by, 1.0, pillar_h, PATYNA_UI_BASE, 1.0);
            }
        }

        // 7. Forest ambient flecks
        for _ in 0..160 {
            let sx = (rng.next_f64() * w as f64).floor() as usize;
            let sy = (175.0 + rng.next_f64() * 300.0).floor() as usize;
            if sx < w && sy < h {
                rock[sy * w + sx] = rgb_to_bgra(pal.mt[2], 255);
            }
        }

        // Composite rock over sky/stars
        for (dst, &src) in frame.iter_mut().zip(rock.iter()) {
            if src[3] != 0 {
                *dst = src;
            }
        }

        // 8. Bottom and inner-edge Bayer dither into `#0B1917`
        let base_px = rgb_to_bgra(PATYNA_UI_BASE, 255);
        for y in 0..h {
            let row = y * w;
            for x in 0..w {
                let inner_dist = if east { x as f64 } else { (w - 1 - x) as f64 };
                let n = bayer_noise(x as i32, y as i32);
                let inner_d = ((44.0 - inner_dist) / 44.0).clamp(0.0, 1.0);
                let bot_d = if y >= 320 {
                    ((y as f64 - 340.0) / 200.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if n < inner_d.max(bot_d) {
                    frame[row + x] = base_px;
                }
            }
        }

        // 9. Valley tower lights
        let mut frame_canvas = PixelCanvas::new(&mut frame, w, h, 0);
        if effects.windows && pal.window_level > 0.0 {
            for win in &valley_windows {
                let a = smoothstep((pal.window_level - 0.79 * win.threshold) / 0.21);
                if a <= 0.0 {
                    continue;
                }
                frame_canvas.fill_local(
                    (win.x - 1) as f64,
                    (win.y - 1) as f64,
                    3.0,
                    4.0,
                    [0xFF, 0xB4, 0x51],
                    0.11 * a,
                );
                let core_rgb = if win.threshold > 0.55 {
                    [0xFF, 0xCD, 0x87]
                } else {
                    [0xFF, 0xAF, 0x55]
                };
                frame_canvas.fill_local(win.x as f64, win.y as f64, 1.0, 2.0, core_rgb, 0.96 * a);
            }
        }

        // 10. Valley night fireflies (included for deterministic full-frame tests)
        for ff in self.valley_fireflies(east, motion_secs, effects) {
            let a = ff.alpha as f64;
            let px = ff.x as f64;
            let py = ff.y as f64;
            frame_canvas.fill_local(px - 2.0, py - 2.0, 5.0, 5.0, [0xA7, 0xFF, 0x71], 0.07 * a);
            frame_canvas.fill_local(px - 1.0, py - 1.0, 3.0, 3.0, [0x9B, 0xFF, 0x83], 0.23 * a);
            frame_canvas.fill_local(px, py, 1.0, 1.0, [0xED, 0xFF, 0xAD], 0.96 * a);
        }

        // Upscale 2x nearest-neighbor into 336x1080 BGRA with smooth inner edge alpha fade
        let mut out = RgbaImage::new((w * 2) as u32, (h * 2) as u32);
        let raw = out.as_mut();
        let stride = w * 2 * 4;
        for y in 0..h {
            let src_row = y * w;
            let dst_row0 = (y * 2) * stride;
            let dst_row1 = dst_row0 + stride;
            for x in 0..w {
                let mut px = frame[src_row + x];
                let inner_frac = if east {
                    x as f64 / w as f64
                } else {
                    (w - 1 - x) as f64 / w as f64
                };
                let fade = (inner_frac / 0.24).clamp(0.0, 1.0);
                px[3] = (fade * 255.0).round() as u8;
                let dx = x * 8;
                raw[dst_row0 + dx..dst_row0 + dx + 4].copy_from_slice(&px);
                raw[dst_row0 + dx + 4..dst_row0 + dx + 8].copy_from_slice(&px);
                raw[dst_row1 + dx..dst_row1 + dx + 4].copy_from_slice(&px);
                raw[dst_row1 + dx + 4..dst_row1 + dx + 8].copy_from_slice(&px);
            }
        }
        out
    }

    pub fn build_valley_image(
        &self,
        east: bool,
        motion_secs: f64,
        effects: PatynaEffects,
    ) -> Arc<RenderImage> {
        let img = self.render_valley_bgra(east, motion_secs, effects);
        Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)))
    }
}

/// Cached Patyna panorama + optional widescreen side valleys refreshed when local minute
/// or widescreen visibility (>= 1400px) changes. Static side valleys omit dynamic fireflies so
/// the GPUI view can render live fireflies over them without re-uploading 336x1080 textures.
pub struct SceneCache {
    pub hour_key: i32,
    pub light: Atmosphere,
    pub prepared: Arc<PatynaPreparedScene>,
    pub effects: PatynaEffects,
    pub rift: Arc<RenderImage>,
    pub west: Option<Arc<RenderImage>>,
    pub east: Option<Arc<RenderImage>>,
}

impl SceneCache {
    pub fn new(hour: f64, with_valleys: bool) -> Self {
        Self::new_with_motion(hour, 0.0, with_valleys)
    }

    pub fn new_with_motion(hour: f64, motion_secs: f64, with_valleys: bool) -> Self {
        let light = atmosphere(hour);
        let prepared = Arc::new(PatynaPreparedScene::new(hour, PATYNA_DEFAULT_SEED));
        let effects = PatynaEffects::ALL;
        let static_valley_effects = PatynaEffects {
            fireflies: false,
            ..effects
        };
        let rift = prepared.build_header_image(motion_secs, effects);
        let (west, east) = if with_valleys {
            (
                Some(prepared.build_valley_image(false, motion_secs, static_valley_effects)),
                Some(prepared.build_valley_image(true, motion_secs, static_valley_effects)),
            )
        } else {
            (None, None)
        };
        Self {
            hour_key: Self::minute_key(hour),
            light,
            prepared,
            effects,
            rift,
            west,
            east,
        }
    }

    #[inline]
    fn minute_key(hour: f64) -> i32 {
        let norm = ((hour % 24.0) + 24.0) % 24.0;
        (norm * 60.0).floor() as i32
    }

    /// Updates cached images only if the minute changed or valleys were toggled across 1400px.
    /// Crossing 1400px toggles valleys without rebuilding the 896x144 header.
    /// Returns old `RenderImage`s that should be dropped from GPU texture memory via `window.drop_image`.
    pub fn sync(&mut self, hour: f64, with_valleys: bool) -> (bool, Vec<Arc<RenderImage>>) {
        self.sync_with_motion(hour, 0.0, with_valleys)
    }

    pub fn sync_with_motion(
        &mut self,
        hour: f64,
        motion_secs: f64,
        with_valleys: bool,
    ) -> (bool, Vec<Arc<RenderImage>>) {
        let key = Self::minute_key(hour);
        let mut stale = Vec::new();
        let mut changed = false;
        let static_valley_effects = PatynaEffects {
            fireflies: false,
            ..self.effects
        };

        if key != self.hour_key {
            let light = atmosphere(hour);
            let prepared = Arc::new(PatynaPreparedScene::new(hour, PATYNA_DEFAULT_SEED));
            stale.push(std::mem::replace(
                &mut self.rift,
                prepared.build_header_image(motion_secs, self.effects),
            ));
            if with_valleys {
                if let Some(old) = self.west.replace(prepared.build_valley_image(
                    false,
                    motion_secs,
                    static_valley_effects,
                )) {
                    stale.push(old);
                }
                if let Some(old) = self.east.replace(prepared.build_valley_image(
                    true,
                    motion_secs,
                    static_valley_effects,
                )) {
                    stale.push(old);
                }
            } else {
                if let Some(old) = self.west.take() {
                    stale.push(old);
                }
                if let Some(old) = self.east.take() {
                    stale.push(old);
                }
            }
            self.light = light;
            self.prepared = prepared;
            self.hour_key = key;
            changed = true;
        } else if with_valleys && self.west.is_none() {
            self.west = Some(self.prepared.build_valley_image(
                false,
                motion_secs,
                static_valley_effects,
            ));
            self.east = Some(self.prepared.build_valley_image(
                true,
                motion_secs,
                static_valley_effects,
            ));
            changed = true;
        } else if !with_valleys && (self.west.is_some() || self.east.is_some()) {
            if let Some(old) = self.west.take() {
                stale.push(old);
            }
            if let Some(old) = self.east.take() {
                stale.push(old);
            }
            changed = true;
        }

        (changed, stale)
    }
}

#[cfg(test)]
mod backdrop_tests {
    use super::*;

    #[test]
    fn western_sky_tapers_past_the_tower_before_the_title() {
        let scene = PatynaPreparedScene::new(18.85, PATYNA_DEFAULT_SEED);
        let base = rgb_to_bgra(PATYNA_UI_BASE, 255);
        let visible = |start: usize| {
            (12..28)
                .map(|y| {
                    (start..start + 16)
                        .filter(|x| scene.rock_layer[y * PATYNA_FULL_W + x] != base)
                        .count()
                })
                .sum::<usize>()
        };
        assert!(visible(32) > visible(72));
        assert!(visible(72) > 0);
        assert_eq!(visible(144), 0);
    }

    #[test]
    fn exposed_valleys_continue_below_the_old_panel_edges() {
        for hour in [12.5, 18.85, 23.0] {
            let scene = PatynaPreparedScene::new(hour, PATYNA_DEFAULT_SEED);
            let base = rgb_to_bgra(PATYNA_UI_BASE, 255);
            for x in [80, 104, 696, 720] {
                let pixels = (222..300)
                    .map(|y| scene.rock_layer[y * PATYNA_FULL_W + x])
                    .filter(|pixel| pixel[3] != 0 && *pixel != base)
                    .count();
                assert!(pixels > 4, "missing forest at x={x}, hour={hour}");
            }
            for y in [160, 219, 220, 280] {
                for x in [174, 626] {
                    assert_eq!(scene.rock_layer[y * PATYNA_FULL_W + x], base);
                }
            }
        }
    }
}
