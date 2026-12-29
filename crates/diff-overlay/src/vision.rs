//! Lightweight, Vanguard-safe ARAM Mayhem Augment Card Detector.
//!
//! Inspired by ARAMHex's narrow-band + frame-diff design, implemented natively in Rust:
//! 1. Only active when `InGame` in `AramMayhem` / `Arena` and the LoL game window is foreground.
//! 2. Captures ONLY the 3 narrow card title strips via GDI `BitBlt` (scaled by window height `H`
//!    from horizontal center so 16:9, 16:10, and 21:9 ultrawide all align identically).
//! 3. Computes a tiny 48x8 luma fingerprint (frame diff) and skips OCR completely when static.
//! 4. Runs built-in Windows 10/11 `Windows.Media.Ocr` (0 MB extra binary bloat) on the 3 strips,
//!    filters out Stat Shards, and fuzzy-matches against the champion's known augment catalog.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use diff_types::{AppPhase, AugmentId, GameMode};
use egui_winit::winit::event_loop::EventLoopProxy;
use tracing::{debug, info};

use crate::state::{OverlayEvent, WindowBounds};

#[derive(Debug, Clone)]
pub struct AugmentCandidate {
    pub id: AugmentId,
    pub norm_name: String,
}

#[derive(Debug, Default)]
pub struct VisionContext {
    pub phase: AppPhase,
    pub mode: Option<GameMode>,
    pub mock_mode: bool,
    pub game_bounds: Option<WindowBounds>,
    pub candidates: Vec<AugmentCandidate>,
}

pub type SharedVisionContext = Arc<Mutex<VisionContext>>;

/// Geometry of the 3 ARAM Mayhem augment cards, anchored symmetrically from screen center
/// and scaled proportionally by window height `H` (works across 16:9, 16:10, and 21:9).
#[derive(Debug, Clone, Copy)]
pub struct CardSlotRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// Computes `count` (3 or 4) card bounding rectangles in screen coordinates given the game window bounds.
/// Pixel-calibrated against real 1920x1080 ARAM Mayhem captures (both 3-card and 4-card layouts):
/// - Inner dark card interior width = 254px / 1079px = 0.2354 * H
/// - Outer card width ≈ 0.294 * H
/// - Center-to-center spacing = 368px / 1079px = 0.3410 * H (identical for 3 and 4 cards!)
/// - 3-card center X = 0.5018 * W, offsets = [-1.0, 0.0, 1.0]
/// - 4-card center X = 0.5001 * W, offsets = [-1.5, -0.5, 0.5, 1.5]
/// - Inner bottom edge Y = 699px / 1079px = 0.6478 * H
pub fn augment_card_rects(win: WindowBounds, count: usize) -> Vec<CardSlotRect> {
    let count = count.clamp(1, 4);
    let center_ratio = if count == 4 { 0.5001 } else { 0.5018 };
    let cx = win.left + win.width * center_ratio;
    let card_w = win.height * 0.294;
    let spacing = win.height * 0.341;
    let card_top = win.top + win.height * 0.166;
    let card_h = win.height * 0.489;
    let half = (count as f32 - 1.0) * 0.5;

    (0..count)
        .map(|i| {
            let offset = i as f32 - half;
            let center_x = cx + offset * spacing;
            CardSlotRect {
                left: center_x - card_w * 0.5,
                top: card_top,
                width: card_w,
                height: card_h,
            }
        })
        .collect()
}

/// Title strips inside each card (Y: 37.0%..45.8% of window height) — tall enough to capture
/// both 1-line and 2-line Polish titles (e.g. "Wyższa Szkoła\nBłaznowania").
fn title_strip_rects(win: WindowBounds, count: usize) -> Vec<(i32, i32, i32, i32)> {
    let cards = augment_card_rects(win, count);
    let y0 = (win.top + win.height * 0.370).round() as i32;
    let h = (win.height * 0.088).round().max(24.0) as i32;
    cards
        .into_iter()
        .map(|c| {
            let pad = c.width * 0.05;
            let x0 = (c.left + pad).round() as i32;
            let w = (c.width - pad * 2.0).round().max(40.0) as i32;
            (x0, y0, w, h)
        })
        .collect()
}

pub fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'ą' => 'a',
            'ć' => 'c',
            'ę' => 'e',
            'ł' => 'l',
            'ń' => 'n',
            'ó' => 'o',
            'ś' => 's',
            'ź' | 'ż' => 'z',
            other => other,
        })
        .collect()
}

fn is_stat_shard_text(norm: &str) -> bool {
    const SHARD_MARKERS: &[&str] = &["shard", "shards", "odlamek", "odłam", "碎片", "かけら"];
    SHARD_MARKERS.iter().any(|m| norm.contains(m))
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    if a_chars.is_empty() {
        return b_chars.len();
    }
    if b_chars.is_empty() {
        return a_chars.len();
    }
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    let mut curr = vec![0usize; b_chars.len() + 1];
    for (i, &ca) in a_chars.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &cb) in b_chars.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b_chars.len()]
}

fn strip_category_badges(raw: &str) -> String {
    // Strip LoL card category tags that may fall inside the bottom of a 2-line title crop
    let mut cleaned = raw.to_string();
    for tag in [
        "Użytkowe",
        "Uzytkowe",
        "Obrażenia",
        "Obrazenia",
        "Ogólne",
        "Ogolne",
        "Odporność",
        "Odpornosc",
        "Utility",
        "Damage",
        "General",
        "Defense",
    ] {
        cleaned = cleaned.replace(tag, " ");
    }
    cleaned
}

pub fn match_augment_text(raw: &str, candidates: &[AugmentCandidate]) -> Option<AugmentId> {
    let cleaned = strip_category_badges(raw);
    let norm = normalize_name(&cleaned);
    if norm.len() < 3 || is_stat_shard_text(&norm) {
        return None;
    }

    let mut best: Option<(AugmentId, f32)> = None;
    for cand in candidates {
        if cand.norm_name.is_empty() {
            continue;
        }
        if cand.norm_name == norm {
            return Some(cand.id);
        }
        let max_len = norm.chars().count().max(cand.norm_name.chars().count()) as f32;
        let dist = levenshtein(&norm, &cand.norm_name) as f32;
        let mut sim = 1.0 - (dist / max_len);
        if norm.len() >= 5 && (cand.norm_name.contains(&norm) || norm.contains(&cand.norm_name)) {
            sim = sim.max(0.84);
        }
        if sim >= 0.68 && best.map(|(_, s)| sim > s).unwrap_or(true) {
            best = Some((cand.id, sim));
        }
    }
    best.map(|(id, _)| id)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };

    /// Captures a small screen rectangle as packed BGRA8 bytes via GDI BitBlt.
    fn capture_bgra(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
        if w <= 0 || h <= 0 {
            return None;
        }
        unsafe {
            let screen_dc = GetDC(None);
            if screen_dc.is_invalid() {
                return None;
            }
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(None, screen_dc);
                return None;
            }
            let bmp = CreateCompatibleBitmap(screen_dc, w, h);
            if bmp.is_invalid() {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(None, screen_dc);
                return None;
            }
            let old = SelectObject(mem_dc, bmp.into());
            let ok = BitBlt(mem_dc, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY).is_ok();

            let mut buf = vec![0u8; (w * h * 4) as usize];
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let copied = if ok {
                GetDIBits(
                    mem_dc,
                    bmp,
                    0,
                    h as u32,
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut bi,
                    DIB_RGB_COLORS,
                ) > 0
            } else {
                false
            };

            SelectObject(mem_dc, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            if copied {
                Some(buf)
            } else {
                None
            }
        }
    }

    /// Computes a tiny 16x4 luma fingerprint for ultra-fast frame-diff gating.
    fn strip_fingerprint(bgra: &[u8], w: i32, h: i32) -> [u8; 64] {
        let mut out = [0u8; 64];
        for gy in 0..4usize {
            let sy = ((gy as f32 + 0.5) * h as f32 / 4.0) as i32;
            let sy = sy.clamp(0, h - 1);
            for gx in 0..16usize {
                let sx = ((gx as f32 + 0.5) * w as f32 / 16.0) as i32;
                let sx = sx.clamp(0, w - 1);
                let idx = ((sy * w + sx) * 4) as usize;
                let b = bgra[idx] as u16;
                let g = bgra[idx + 1] as u16;
                let r = bgra[idx + 2] as u16;
                out[gy * 16 + gx] = ((r * 77 + g * 150 + b * 29) >> 8) as u8;
            }
        }
        out
    }

    fn mean_abs_diff(a: &[u8; 64], b: &[u8; 64]) -> f32 {
        let sum: u32 = a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| x.abs_diff(y) as u32)
            .sum();
        sum as f32 / 64.0
    }

    fn ocr_strip(engine: &OcrEngine, bgra: &[u8], w: i32, h: i32) -> Option<String> {
        let writer = DataWriter::new().ok()?;
        writer.WriteBytes(bgra).ok()?;
        let ibuf = writer.DetachBuffer().ok()?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(
            &ibuf,
            BitmapPixelFormat::Bgra8,
            w,
            h,
        )
        .ok()?;
        let op = engine.RecognizeAsync(&bmp).ok()?;
        let res = op.join().ok()?;
        let text = res.Text().ok()?.to_string_lossy();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    pub fn spawn_augment_scanner(ctx: SharedVisionContext, proxy: EventLoopProxy<OverlayEvent>) {
        thread::spawn(move || {
            let engine = match OcrEngine::TryCreateFromUserProfileLanguages() {
                Ok(e) => {
                    info!("Live Augment Vision Scanner active (GDI BitBlt + Windows.Media.Ocr)");
                    e
                }
                Err(err) => {
                    debug!(error = ?err, "Windows.Media.Ocr unavailable; live scanner disabled");
                    return;
                }
            };

            let mut last_fps: Option<[[u8; 64]; 7]> = None;
            let mut active_slots: Vec<Option<AugmentId>> = Vec::new();
            let mut preferred_layout: usize = 3;
            let mut misses: u8 = 0;

            loop {
                let (should_scan, game_bounds, candidates) = {
                    let guard = ctx.lock().unwrap();
                    let ok = !guard.mock_mode
                        && guard.phase == AppPhase::InGame
                        && matches!(guard.mode, Some(GameMode::AramMayhem | GameMode::Arena))
                        && guard.game_bounds.map(|b| b.foreground).unwrap_or(false)
                        && !guard.candidates.is_empty();
                    (ok, guard.game_bounds, if ok { guard.candidates.clone() } else { Vec::new() })
                };

                if !should_scan {
                    if active_slots.iter().any(|s| s.is_some()) {
                        active_slots.clear();
                        let _ = proxy.send_event(OverlayEvent::LiveAugmentsCleared {
                            picked_slot: None,
                        });
                    }
                    last_fps = None;
                    misses = 0;
                    thread::sleep(Duration::from_millis(450));
                    continue;
                }

                let win = game_bounds.unwrap();
                let rects_3 = title_strip_rects(win, 3);
                let rects_4 = title_strip_rects(win, 4);
                let mut all_rects = Vec::with_capacity(7);
                all_rects.extend_from_slice(&rects_3);
                all_rects.extend_from_slice(&rects_4);

                let mut captures: Vec<(Vec<u8>, i32, i32)> = Vec::with_capacity(7);
                let mut fps = [[0u8; 64]; 7];
                let mut capture_ok = true;

                for (i, &(x, y, w, h)) in all_rects.iter().enumerate() {
                    if let Some(bgra) = capture_bgra(x, y, w, h) {
                        fps[i] = strip_fingerprint(&bgra, w, h);
                        captures.push((bgra, w, h));
                    } else {
                        capture_ok = false;
                        break;
                    }
                }

                if !capture_ok {
                    thread::sleep(Duration::from_millis(350));
                    continue;
                }

                // Frame-diff gate: skip OCR completely if all 3-card & 4-card strips are static
                let unchanged = last_fps
                    .as_ref()
                    .map(|prev| (0..7).all(|i| mean_abs_diff(&prev[i], &fps[i]) < 2.5))
                    .unwrap_or(false);

                if unchanged {
                    thread::sleep(Duration::from_millis(260));
                    continue;
                }
                last_fps = Some(fps);

                let scan_layout = |count: usize| -> (Vec<Option<AugmentId>>, usize) {
                    let slice = if count == 3 {
                        &captures[0..3]
                    } else {
                        &captures[3..7]
                    };
                    let mut detected = vec![None; count];
                    let mut matched = 0usize;
                    for (i, (bgra, w, h)) in slice.iter().enumerate() {
                        if let Some(txt) = ocr_strip(&engine, bgra, *w, *h) {
                            if let Some(id) = match_augment_text(&txt, &candidates) {
                                detected[i] = Some(id);
                                matched += 1;
                            }
                        }
                    }
                    (detected, matched)
                };

                let alt_layout = if preferred_layout == 4 { 3 } else { 4 };
                let (first_slots, first_matched) = scan_layout(preferred_layout);
                let (best_slots, best_matched) = if first_matched >= preferred_layout {
                    // Full match on preferred layout — no need to OCR the alternate layout
                    (first_slots, first_matched)
                } else {
                    let (alt_slots, alt_matched) = scan_layout(alt_layout);
                    if alt_matched > first_matched {
                        preferred_layout = alt_layout;
                        (alt_slots, alt_matched)
                    } else {
                        (first_slots, first_matched)
                    }
                };

                if best_matched >= 2 {
                    misses = 0;
                    if best_slots != active_slots {
                        active_slots = best_slots.clone();
                        if proxy
                            .send_event(OverlayEvent::LiveAugmentsDetected { slots: best_slots })
                            .is_err()
                        {
                            break;
                        }
                    }
                } else if active_slots.iter().any(|s| s.is_some()) {
                    misses += 1;
                    // Require 2 consecutive misses (~500ms) before clearing to prevent flicker during reroll
                    if misses >= 2 {
                        let slot_count = active_slots.len().clamp(3, 4);
                        let picked_slot = crate::win32::cursor_position().and_then(|(mx, my)| {
                            let cards = augment_card_rects(win, slot_count);
                            cards.iter().position(|c| {
                                mx >= c.left
                                    && mx <= c.left + c.width
                                    && my >= c.top
                                    && my <= c.top + c.height
                            })
                        });
                        active_slots.clear();
                        misses = 0;
                        if proxy
                            .send_event(OverlayEvent::LiveAugmentsCleared { picked_slot })
                            .is_err()
                        {
                            break;
                        }
                    }
                }

                thread::sleep(Duration::from_millis(280));
            }
        });
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn spawn_augment_scanner(_ctx: SharedVisionContext, _proxy: EventLoopProxy<OverlayEvent>) {}
}

pub use imp::spawn_augment_scanner;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_rects_center_symmetrically_on_16_9_and_21_9() {
        let win_16_9 = WindowBounds {
            left: 0.0,
            top: 0.0,
            width: 1920.0,
            height: 1080.0,
            foreground: true,
        };
        let c16 = augment_card_rects(win_16_9, 3);
        assert_eq!(c16.len(), 3);
        assert!((c16[1].left + c16[1].width * 0.5 - 1920.0 * 0.5018).abs() < 0.5);

        let c16_4 = augment_card_rects(win_16_9, 4);
        assert_eq!(c16_4.len(), 4);
        // 4-card centers at 1920x1080: ~407.7, ~776.0, ~1144.3, ~1512.5
        let c0 = c16_4[0].left + c16_4[0].width * 0.5;
        let c3 = c16_4[3].left + c16_4[3].width * 0.5;
        assert!(((c0 + c3) * 0.5 - 1920.0 * 0.5001).abs() < 0.5);
        assert!(((c16_4[1].left - c16_4[0].left) - 1080.0 * 0.341).abs() < 0.5);

        let win_21_9 = WindowBounds {
            left: 0.0,
            top: 0.0,
            width: 3440.0,
            height: 1440.0,
            foreground: true,
        };
        let c21 = augment_card_rects(win_21_9, 3);
        assert!((c21[1].left + c21[1].width * 0.5 - 3440.0 * 0.5018).abs() < 0.5);
        // Spacing scales strictly by H, not W
        let spacing_21 = (c21[2].left - c21[0].left) * 0.5;
        assert!((spacing_21 - 1440.0 * 0.341).abs() < 1.0);
    }

    #[test]
    fn fuzzy_matcher_handles_ocr_noise_and_rejects_shards() {
        let candidates = vec![
            AugmentCandidate {
                id: AugmentId(101),
                norm_name: normalize_name("Magic Missile"),
            },
            AugmentCandidate {
                id: AugmentId(102),
                norm_name: normalize_name("Shrink Ray"),
            },
            AugmentCandidate {
                id: AugmentId(103),
                norm_name: normalize_name("Firebrand"),
            },
        ];

        assert_eq!(match_augment_text("Magic Missile", &candidates), Some(AugmentId(101)));
        assert_eq!(match_augment_text("Maglc Missi1e", &candidates), Some(AugmentId(101)));
        assert_eq!(match_augment_text("Shrink Ray", &candidates), Some(AugmentId(102)));
        assert_eq!(match_augment_text("Ability Haste Shard", &candidates), None);

        let pl_candidates = vec![
            AugmentCandidate {
                id: AugmentId(201),
                norm_name: normalize_name("Magiczny Czar"),
            },
            AugmentCandidate {
                id: AugmentId(202),
                norm_name: normalize_name("Złupienie"),
            },
            AugmentCandidate {
                id: AugmentId(203),
                norm_name: normalize_name("Upadek Icathii"),
            },
        ];
        assert_eq!(match_augment_text("Magiczny Czar", &pl_candidates), Some(AugmentId(201)));
        assert_eq!(match_augment_text("Zlupienie", &pl_candidates), Some(AugmentId(202)));
        assert_eq!(match_augment_text("Upadek lcathii", &pl_candidates), Some(AugmentId(203)));
    }
}
