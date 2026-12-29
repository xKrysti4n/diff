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

/// Cached panorama + optional widescreen side valleys refreshed only when local minute,
/// widescreen visibility (>= 1400px), or window focus changes.
pub struct SceneCache {
    pub hour_key: i32,
    pub light: Atmosphere,
    pub rift: Arc<RenderImage>,
    pub west: Option<Arc<RenderImage>>,
    pub east: Option<Arc<RenderImage>>,
}

impl SceneCache {
    pub fn new(hour: f64, with_valleys: bool) -> Self {
        let light = atmosphere(hour);
        let rift = build_rift_image(&light);
        let (west, east) = if with_valleys {
            (
                Some(build_valley_image(&light, false)),
                Some(build_valley_image(&light, true)),
            )
        } else {
            (None, None)
        };
        Self {
            hour_key: (hour * 60.0).round() as i32,
            light,
            rift,
            west,
            east,
        }
    }

    /// Updates cached images only if the minute changed or valleys were newly revealed.
    /// Returns old `RenderImage`s that should be dropped from GPU texture memory via `window.drop_image`.
    pub fn sync(&mut self, hour: f64, with_valleys: bool) -> (bool, Vec<Arc<RenderImage>>) {
        let key = (hour * 60.0).round() as i32;
        let mut stale = Vec::new();
        let mut changed = false;

        if key != self.hour_key {
            let light = atmosphere(hour);
            stale.push(std::mem::replace(&mut self.rift, build_rift_image(&light)));
            if with_valleys {
                if let Some(old) = self.west.replace(build_valley_image(&light, false)) {
                    stale.push(old);
                }
                if let Some(old) = self.east.replace(build_valley_image(&light, true)) {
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
            self.hour_key = key;
            changed = true;
        } else if with_valleys && self.west.is_none() {
            self.west = Some(build_valley_image(&self.light, false));
            self.east = Some(build_valley_image(&self.light, true));
            changed = true;
        }

        (changed, stale)
    }
}
