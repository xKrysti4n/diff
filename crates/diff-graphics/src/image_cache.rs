//! Shared byte-budgeted LRU image cache with separate tracking for CPU decoded image
//! bytes and GPU texture bytes, local disk persistence, and off-UI-thread decoding.
//! Supports both square game icons (champions, items, runes, spells, augments) and
//! Bayer 4x4 dithered hero splash backdrops.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::RenderImage;
use image::{Frame, RgbaImage, imageops::FilterType};
use smallvec::SmallVec;
use tokio::sync::{Notify, Semaphore};
use tracing::{debug, warn};

use crate::regions::{RuneterraRegion, dither_hero_splash_bgra};

/// Default decoded CPU image memory cap (28 MiB).
pub const DEFAULT_MAX_DECODED_BYTES: usize = 28 * 1024 * 1024;
/// Default GPU texture memory cap (44 MiB).
pub const DEFAULT_MAX_GPU_BYTES: usize = 44 * 1024 * 1024;
/// Target square dimension for decoded game icons (96x96 = 36 KiB BGRA, crisp at 2x DPI).
const ICON_DECODE_DIM: u32 = 96;
/// High-resolution Draft suggestion card dimensions (matches ~1:0.86 card aspect at 2x DPI).
const DRAFT_CARD_W: u32 = 308;
const DRAFT_CARD_H: u32 = 264;
/// High-resolution Draft team-rail lane backdrop dimensions (crisp wide splash at 2x DPI).
const DRAFT_LANE_W: u32 = 460;
const DRAFT_LANE_H: u32 = 220;

#[derive(Debug, Clone, Copy, Default)]
pub struct CacheStats {
    pub entry_count: usize,
    pub decoded_bytes: usize,
    pub gpu_texture_bytes: usize,
    pub max_decoded_bytes: usize,
    pub max_gpu_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub failed_count: usize,
}

#[derive(Clone)]
pub enum ImageLookup {
    Ready(Arc<RenderImage>),
    Loading,
    Failed,
}

/// Cap on remembered failed image URLs so repeated bad URLs cannot grow unboundedly.
const MAX_FAILED_URLS: usize = 1024;

struct CachedEntry {
    image: Arc<RenderImage>,
    decoded_bytes: usize,
    gpu_texture_bytes: usize,
    last_used: u64,
}

struct CacheInner {
    entries: HashMap<String, CachedEntry>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    pending_gpu_drops: Vec<Arc<RenderImage>>,
    access_seq: u64,
    decoded_bytes: usize,
    gpu_texture_bytes: usize,
    max_decoded_bytes: usize,
    max_gpu_bytes: usize,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl CacheInner {
    fn new(max_decoded_bytes: usize, max_gpu_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            pending_gpu_drops: Vec::new(),
            access_seq: 0,
            decoded_bytes: 0,
            gpu_texture_bytes: 0,
            max_decoded_bytes,
            max_gpu_bytes,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    #[inline]
    fn next_seq(&mut self) -> u64 {
        self.access_seq = self.access_seq.wrapping_add(1);
        self.access_seq
    }

    fn record_failure(&mut self, key: String) {
        self.in_flight.remove(&key);
        if self.failed.len() >= MAX_FAILED_URLS {
            self.failed.clear();
        }
        self.failed.insert(key);
    }

    fn insert(
        &mut self,
        key: String,
        image: Arc<RenderImage>,
        decoded_bytes: usize,
        gpu_texture_bytes: usize,
    ) {
        self.in_flight.remove(&key);
        self.failed.remove(&key);

        if let Some(old) = self.entries.remove(&key) {
            self.decoded_bytes = self.decoded_bytes.saturating_sub(old.decoded_bytes);
            self.gpu_texture_bytes = self.gpu_texture_bytes.saturating_sub(old.gpu_texture_bytes);
            self.pending_gpu_drops.push(old.image);
        }

        let seq = self.next_seq();
        self.decoded_bytes += decoded_bytes;
        self.gpu_texture_bytes += gpu_texture_bytes;
        self.entries.insert(
            key,
            CachedEntry {
                image,
                decoded_bytes,
                gpu_texture_bytes,
                last_used: seq,
            },
        );
        self.evict_over_budget();
    }

    fn evict_over_budget(&mut self) {
        while (self.decoded_bytes > self.max_decoded_bytes
            || self.gpu_texture_bytes > self.max_gpu_bytes)
            && self.entries.len() > 1
        {
            let Some(oldest_key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(evicted) = self.entries.remove(&oldest_key) {
                self.decoded_bytes = self.decoded_bytes.saturating_sub(evicted.decoded_bytes);
                self.gpu_texture_bytes = self
                    .gpu_texture_bytes
                    .saturating_sub(evicted.gpu_texture_bytes);
                self.pending_gpu_drops.push(evicted.image);
                self.evictions += 1;
            }
        }
    }
}

pub struct SharedImageCache {
    inner: Mutex<CacheInner>,
    disk_dir: PathBuf,
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
    notify: Arc<Notify>,
}

impl SharedImageCache {
    pub fn new(max_decoded_bytes: usize, max_gpu_bytes: usize) -> Arc<Self> {
        let disk_dir = diff_core::app_data_dir().join("cache").join("icons");
        let _ = std::fs::create_dir_all(&disk_dir);
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent("diff-desktop/0.1")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Arc::new(Self {
            inner: Mutex::new(CacheInner::new(max_decoded_bytes, max_gpu_bytes)),
            disk_dir,
            client,
            semaphore: Arc::new(Semaphore::new(8)),
            notify: Arc::new(Notify::new()),
        })
    }

    pub fn notify(&self) -> Arc<Notify> {
        self.notify.clone()
    }

    pub fn stats(&self) -> CacheStats {
        let g = self.inner.lock().unwrap();
        CacheStats {
            entry_count: g.entries.len(),
            decoded_bytes: g.decoded_bytes,
            gpu_texture_bytes: g.gpu_texture_bytes,
            max_decoded_bytes: g.max_decoded_bytes,
            max_gpu_bytes: g.max_gpu_bytes,
            hits: g.hits,
            misses: g.misses,
            evictions: g.evictions,
            failed_count: g.failed.len(),
        }
    }

    pub fn take_evicted_gpu_images(&self) -> Vec<Arc<RenderImage>> {
        let mut g = self.inner.lock().unwrap();
        std::mem::take(&mut g.pending_gpu_drops)
    }

    pub fn clear_failures(&self) {
        let mut g = self.inner.lock().unwrap();
        g.failed.clear();
    }

    /// Lookup or request a game icon (cropped 4.5% to strip black Riot border, resized to 96x96).
    pub fn get_or_request(self: &Arc<Self>, url: &str, rt: &tokio::runtime::Handle) -> ImageLookup {
        self.get_or_request_icon_mode(url, true, rt)
    }

    /// Lookup or request an uncropped icon (for runes, augments, items where edge content matters).
    pub fn get_or_request_uncropped(
        self: &Arc<Self>,
        url: &str,
        rt: &tokio::runtime::Handle,
    ) -> ImageLookup {
        self.get_or_request_icon_mode(url, false, rt)
    }

    fn get_or_request_icon_mode(
        self: &Arc<Self>,
        url: &str,
        crop_border: bool,
        rt: &tokio::runtime::Handle,
    ) -> ImageLookup {
        let should_spawn = {
            let mut g = self.inner.lock().unwrap();
            if g.entries.contains_key(url) {
                let seq = g.next_seq();
                g.hits += 1;
                let entry = g.entries.get_mut(url).unwrap();
                entry.last_used = seq;
                return ImageLookup::Ready(entry.image.clone());
            }
            if g.failed.contains(url) {
                return ImageLookup::Failed;
            }
            if g.in_flight.contains(url) {
                return ImageLookup::Loading;
            }
            g.misses += 1;
            g.in_flight.insert(url.to_string());
            true
        };

        if should_spawn {
            let cache = Arc::clone(self);
            let url_owned = url.to_string();
            rt.spawn(async move {
                cache.load_icon_off_thread(url_owned, crop_border).await;
            });
        }

        ImageLookup::Loading
    }

    /// Lookup or request a high-resolution, cover-cropped (`center 17%`) Draft suggestion card
    /// from Riot's `loading/*_0.jpg` portrait, with smooth Obsidian vignette baked into BGRA.
    pub fn get_or_request_draft_card(
        self: &Arc<Self>,
        url: &str,
        rt: &tokio::runtime::Handle,
    ) -> ImageLookup {
        let cache_key = format!("draft_card:{url}");
        let should_spawn = {
            let mut g = self.inner.lock().unwrap();
            if g.entries.contains_key(&cache_key) {
                let seq = g.next_seq();
                g.hits += 1;
                let entry = g.entries.get_mut(&cache_key).unwrap();
                entry.last_used = seq;
                return ImageLookup::Ready(entry.image.clone());
            }
            if g.failed.contains(&cache_key) {
                return ImageLookup::Failed;
            }
            if g.in_flight.contains(&cache_key) {
                return ImageLookup::Loading;
            }
            g.misses += 1;
            g.in_flight.insert(cache_key.clone());
            true
        };

        if should_spawn {
            let cache = Arc::clone(self);
            let url_owned = url.to_string();
            rt.spawn(async move {
                cache.load_draft_card_off_thread(cache_key, url_owned).await;
            });
        }

        ImageLookup::Loading
    }

    /// Lookup or request a high-resolution, cover-cropped (`68% 30%`) Draft team-rail lane
    /// backdrop from Riot's `splash/*_0.jpg`, with smooth directional Obsidian fade baked in.
    pub fn get_or_request_draft_lane(
        self: &Arc<Self>,
        url: &str,
        is_enemy: bool,
        rt: &tokio::runtime::Handle,
    ) -> ImageLookup {
        let side = if is_enemy { "R" } else { "L" };
        let cache_key = format!("draft_lane:{side}:{url}");
        let should_spawn = {
            let mut g = self.inner.lock().unwrap();
            if g.entries.contains_key(&cache_key) {
                let seq = g.next_seq();
                g.hits += 1;
                let entry = g.entries.get_mut(&cache_key).unwrap();
                entry.last_used = seq;
                return ImageLookup::Ready(entry.image.clone());
            }
            if g.failed.contains(&cache_key) {
                return ImageLookup::Failed;
            }
            if g.in_flight.contains(&cache_key) {
                return ImageLookup::Loading;
            }
            g.misses += 1;
            g.in_flight.insert(cache_key.clone());
            true
        };

        if should_spawn {
            let cache = Arc::clone(self);
            let url_owned = url.to_string();
            rt.spawn(async move {
                cache
                    .load_draft_lane_off_thread(cache_key, url_owned, is_enemy)
                    .await;
            });
        }

        ImageLookup::Loading
    }

    /// Lookup or request a Bayer 4x4 dithered Champion Hero splash backdrop in the champion's
    /// Runeterra region palette. Decoded and dithered off the UI thread.
    pub fn get_or_request_dithered_splash(
        self: &Arc<Self>,
        url: &str,
        region: RuneterraRegion,
        cross: [f32; 2],
        champion_key: Option<String>,
        rt: &tokio::runtime::Handle,
    ) -> ImageLookup {
        let cache_key = format!("bayer_splash:{region:?}:{url}");
        let should_spawn = {
            let mut g = self.inner.lock().unwrap();
            if g.entries.contains_key(&cache_key) {
                let seq = g.next_seq();
                g.hits += 1;
                let entry = g.entries.get_mut(&cache_key).unwrap();
                entry.last_used = seq;
                return ImageLookup::Ready(entry.image.clone());
            }
            if g.failed.contains(&cache_key) {
                return ImageLookup::Failed;
            }
            if g.in_flight.contains(&cache_key) {
                return ImageLookup::Loading;
            }
            g.misses += 1;
            g.in_flight.insert(cache_key.clone());
            true
        };

        if should_spawn {
            let cache = Arc::clone(self);
            let url_owned = url.to_string();
            rt.spawn(async move {
                cache
                    .load_dithered_splash_off_thread(
                        cache_key,
                        url_owned,
                        region,
                        cross,
                        champion_key,
                    )
                    .await;
            });
        }

        ImageLookup::Loading
    }

    pub fn insert_bgra(&self, key: String, img: RgbaImage) {
        let (decoded_bytes, gpu_texture_bytes) = image_byte_accounting(&img);
        let render_img = Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
        let mut g = self.inner.lock().unwrap();
        g.insert(key, render_img, decoded_bytes, gpu_texture_bytes);
    }

    async fn read_or_fetch(&self, url: &str) -> Result<Vec<u8>, String> {
        let disk_path = self.disk_path_for_url(url);
        match tokio::fs::read(&disk_path).await {
            Ok(data) if !data.is_empty() => Ok(data),
            _ => {
                let data = self.fetch_bytes(url).await?;
                let _ = tokio::fs::write(&disk_path, &data).await;
                Ok(data)
            }
        }
    }

    async fn load_icon_off_thread(&self, url: String, crop_border: bool) {
        let _permit = match self.semaphore.acquire().await {
            Ok(p) => p,
            Err(_) => return,
        };

        match self.read_or_fetch(&url).await {
            Ok(raw) => {
                let decoded =
                    tokio::task::spawn_blocking(move || decode_icon_bgra(&raw, crop_border))
                        .await
                        .ok()
                        .and_then(|r| r.ok());
                match decoded {
                    Some((img, decoded_bytes, gpu_texture_bytes)) => {
                        let render_img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
                        {
                            let mut g = self.inner.lock().unwrap();
                            g.insert(url, render_img, decoded_bytes, gpu_texture_bytes);
                        }
                        self.notify.notify_waiters();
                    }
                    None => {
                        warn!(%url, "Failed to decode game icon");
                        let mut g = self.inner.lock().unwrap();
                        g.record_failure(url);
                        self.notify.notify_waiters();
                    }
                }
            }
            Err(err) => {
                debug!(%url, error = %err, "Failed to fetch game icon");
                let mut g = self.inner.lock().unwrap();
                g.record_failure(url);
                self.notify.notify_waiters();
            }
        }
    }

    async fn load_draft_card_off_thread(&self, cache_key: String, url: String) {
        let _permit = match self.semaphore.acquire().await {
            Ok(p) => p,
            Err(_) => return,
        };

        match self.read_or_fetch(&url).await {
            Ok(raw) => {
                let decoded = tokio::task::spawn_blocking(move || decode_draft_card_bgra(&raw))
                    .await
                    .ok()
                    .and_then(|r| r.ok());
                match decoded {
                    Some((img, decoded_bytes, gpu_texture_bytes)) => {
                        let render_img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
                        {
                            let mut g = self.inner.lock().unwrap();
                            g.insert(cache_key, render_img, decoded_bytes, gpu_texture_bytes);
                        }
                        self.notify.notify_waiters();
                    }
                    None => {
                        warn!(%url, "Failed to decode draft card artwork");
                        let mut g = self.inner.lock().unwrap();
                        g.record_failure(cache_key);
                        self.notify.notify_waiters();
                    }
                }
            }
            Err(err) => {
                debug!(%url, error = %err, "Failed to fetch draft card artwork");
                let mut g = self.inner.lock().unwrap();
                g.record_failure(cache_key);
                self.notify.notify_waiters();
            }
        }
    }

    async fn load_draft_lane_off_thread(&self, cache_key: String, url: String, is_enemy: bool) {
        let _permit = match self.semaphore.acquire().await {
            Ok(p) => p,
            Err(_) => return,
        };

        match self.read_or_fetch(&url).await {
            Ok(raw) => {
                let decoded =
                    tokio::task::spawn_blocking(move || decode_draft_lane_bgra(&raw, is_enemy))
                        .await
                        .ok()
                        .and_then(|r| r.ok());
                match decoded {
                    Some((img, decoded_bytes, gpu_texture_bytes)) => {
                        let render_img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
                        {
                            let mut g = self.inner.lock().unwrap();
                            g.insert(cache_key, render_img, decoded_bytes, gpu_texture_bytes);
                        }
                        self.notify.notify_waiters();
                    }
                    None => {
                        warn!(%url, "Failed to decode draft lane splash");
                        let mut g = self.inner.lock().unwrap();
                        g.record_failure(cache_key);
                        self.notify.notify_waiters();
                    }
                }
            }
            Err(err) => {
                debug!(%url, error = %err, "Failed to fetch draft lane splash");
                let mut g = self.inner.lock().unwrap();
                g.record_failure(cache_key);
                self.notify.notify_waiters();
            }
        }
    }

    async fn load_dithered_splash_off_thread(
        &self,
        cache_key: String,
        url: String,
        region: RuneterraRegion,
        cross: [f32; 2],
        champion_key: Option<String>,
    ) {
        let _permit = match self.semaphore.acquire().await {
            Ok(p) => p,
            Err(_) => return,
        };

        match self.read_or_fetch(&url).await {
            Ok(raw) => {
                let decoded = tokio::task::spawn_blocking(move || {
                    let dyn_img = image::load_from_memory(&raw).map_err(|e| e.to_string())?;
                    let rgba = dyn_img.to_rgba8();
                    let dithered =
                        dither_hero_splash_bgra(&rgba, region, cross, champion_key.as_deref());
                    let (decoded_bytes, gpu_bytes) = image_byte_accounting(&dithered);
                    Ok::<_, String>((dithered, decoded_bytes, gpu_bytes))
                })
                .await
                .ok()
                .and_then(|r| r.ok());

                match decoded {
                    Some((img, decoded_bytes, gpu_texture_bytes)) => {
                        let render_img =
                            Arc::new(RenderImage::new(SmallVec::from_elem(Frame::new(img), 1)));
                        {
                            let mut g = self.inner.lock().unwrap();
                            g.insert(cache_key, render_img, decoded_bytes, gpu_texture_bytes);
                        }
                        self.notify.notify_waiters();
                    }
                    None => {
                        warn!(%url, "Failed to decode/dither hero splash");
                        let mut g = self.inner.lock().unwrap();
                        g.record_failure(cache_key);
                        self.notify.notify_waiters();
                    }
                }
            }
            Err(err) => {
                debug!(%url, error = %err, "Failed to fetch hero splash");
                let mut g = self.inner.lock().unwrap();
                g.record_failure(cache_key);
                self.notify.notify_waiters();
            }
        }
    }

    async fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| e.to_string())
    }

    fn disk_path_for_url(&self, url: &str) -> PathBuf {
        let mut hash: u64 = 0xcbf29ce484222325;
        for b in url.as_bytes() {
            hash ^= *b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        let stem = url
            .rsplit('/')
            .next()
            .unwrap_or("icon")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(32)
            .collect::<String>();
        self.disk_dir.join(format!("{stem}_{hash:016x}.img"))
    }
}

fn image_byte_accounting(img: &RgbaImage) -> (usize, usize) {
    let w = img.width() as usize;
    let h = img.height() as usize;
    let decoded_bytes = w * h * 4;
    let row_pitch = (w * 4).div_ceil(256) * 256;
    let gpu_texture_bytes = row_pitch * h;
    (decoded_bytes, gpu_texture_bytes)
}

fn decode_icon_bgra(raw: &[u8], crop_border: bool) -> Result<(RgbaImage, usize, usize), String> {
    let dyn_img = image::load_from_memory(raw).map_err(|e| e.to_string())?;
    let rgba = dyn_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let base = if crop_border {
        let crop_x = ((w as f32) * 0.045).round() as u32;
        let crop_y = ((h as f32) * 0.045).round() as u32;
        let cw = w.saturating_sub(crop_x * 2).max(1);
        let ch = h.saturating_sub(crop_y * 2).max(1);
        image::imageops::crop_imm(&rgba, crop_x, crop_y, cw, ch).to_image()
    } else {
        rgba
    };
    let mut resized = if base.width() != ICON_DECODE_DIM || base.height() != ICON_DECODE_DIM {
        image::imageops::resize(
            &base,
            ICON_DECODE_DIM,
            ICON_DECODE_DIM,
            FilterType::Triangle,
        )
    } else {
        base
    };

    for px in resized.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }

    let (decoded_bytes, gpu_texture_bytes) = image_byte_accounting(&resized);
    Ok((resized, decoded_bytes, gpu_texture_bytes))
}

/// Cover-crop `src` into exact `(dst_w, dst_h)` using CSS `object-position: (pos_x, pos_y)`
/// (in `0.0..=1.0`) with sharp `CatmullRom` resampling.
fn cover_crop_resize(src: &RgbaImage, dst_w: u32, dst_h: u32, pos_x: f32, pos_y: f32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    let sw_f = sw.max(1) as f32;
    let sh_f = sh.max(1) as f32;
    let dst_aspect = dst_w as f32 / dst_h as f32;
    let src_aspect = sw_f / sh_f;

    let (crop_w, crop_h) = if src_aspect > dst_aspect {
        let ch = sh_f;
        let cw = (ch * dst_aspect).min(sw_f);
        (cw, ch)
    } else {
        let cw = sw_f;
        let ch = (cw / dst_aspect).min(sh_f);
        (cw, ch)
    };

    let x0 = ((sw_f - crop_w) * pos_x.clamp(0.0, 1.0)).round() as u32;
    let y0 = ((sh_f - crop_h) * pos_y.clamp(0.0, 1.0)).round() as u32;
    let cw_u = (crop_w.round() as u32).max(1).min(sw.saturating_sub(x0));
    let ch_u = (crop_h.round() as u32).max(1).min(sh.saturating_sub(y0));
    let cropped = image::imageops::crop_imm(src, x0, y0, cw_u, ch_u).to_image();

    if cropped.width() == dst_w && cropped.height() == dst_h {
        cropped
    } else {
        image::imageops::resize(&cropped, dst_w, dst_h, FilterType::CatmullRom)
    }
}

/// High-res Draft suggestion card (`loading/*_0.jpg` -> `308x264` BGRA) with smooth
/// Obsidian corner & bottom vignette baked directly into pixels (zero D3D11 gradient artifacts).
fn decode_draft_card_bgra(raw: &[u8]) -> Result<(RgbaImage, usize, usize), String> {
    let dyn_img = image::load_from_memory(raw).map_err(|e| e.to_string())?;
    let rgba = dyn_img.to_rgba8();
    let mut img = cover_crop_resize(&rgba, DRAFT_CARD_W, DRAFT_CARD_H, 0.50, 0.17);

    let w_f = DRAFT_CARD_W as f32;
    let h_f = DRAFT_CARD_H as f32;
    for y in 0..DRAFT_CARD_H {
        let ny = y as f32 / h_f;
        // Bottom fade matching CSS `linear-gradient(180deg, transparent 42%, rgba(9,9,11,0.92) 100%)`
        let bot_t = ((ny - 0.42) / 0.58).clamp(0.0, 1.0);
        let bot_a = bot_t * bot_t * 0.92;
        for x in 0..DRAFT_CARD_W {
            let nx = x as f32 / w_f;
            // Top-left diagonal tier badge shade matching `.df-card::before`
            let diag = (nx * 0.65 + ny * 0.75).clamp(0.0, 1.0);
            let tl_t = ((0.40 - diag) / 0.40).clamp(0.0, 1.0);
            let tl_a = tl_t * tl_t * 0.62;

            let shade = (1.0 - (1.0 - bot_a) * (1.0 - tl_a)).clamp(0.0, 0.96);
            let p = img.get_pixel_mut(x, y);
            let r = (p[0] as f32 * (1.0 - shade) + 9.0 * shade).round() as u8;
            let g = (p[1] as f32 * (1.0 - shade) + 9.0 * shade).round() as u8;
            let b = (p[2] as f32 * (1.0 - shade) + 11.0 * shade).round() as u8;
            // Straight BGRA for GPUI RenderImage
            *p = image::Rgba([b, g, r, 255]);
        }
    }

    let (decoded_bytes, gpu_texture_bytes) = image_byte_accounting(&img);
    Ok((img, decoded_bytes, gpu_texture_bytes))
}

/// High-res Draft team-rail lane backdrop (`splash/*_0.jpg` -> `460x220` BGRA) with
/// directional Obsidian text-legibility fade baked directly into pixels.
fn decode_draft_lane_bgra(raw: &[u8], is_enemy: bool) -> Result<(RgbaImage, usize, usize), String> {
    let dyn_img = image::load_from_memory(raw).map_err(|e| e.to_string())?;
    let rgba = dyn_img.to_rgba8();
    let pos_x = if is_enemy { 0.34 } else { 0.68 };
    let mut img = cover_crop_resize(&rgba, DRAFT_LANE_W, DRAFT_LANE_H, pos_x, 0.28);

    let w_f = DRAFT_LANE_W as f32;
    let h_f = DRAFT_LANE_H as f32;
    for y in 0..DRAFT_LANE_H {
        let ny = y as f32 / h_f;
        let bot_t = ((ny - 0.55) / 0.45).clamp(0.0, 1.0);
        let bot_a = bot_t * 0.48;
        for x in 0..DRAFT_LANE_W {
            let nx = x as f32 / w_f;
            let side_d = if is_enemy { 1.0 - nx } else { nx };
            // Smooth fade from text edge (0.95) across to artwork edge (0.14)
            let side_t = ((0.88 - side_d) / 0.88).clamp(0.0, 1.0);
            let side_a = 0.14 + side_t.powf(1.35) * 0.81;

            let shade = (1.0 - (1.0 - side_a) * (1.0 - bot_a)).clamp(0.0, 0.96);
            let p = img.get_pixel_mut(x, y);
            let r = (p[0] as f32 * (1.0 - shade) + 9.0 * shade).round() as u8;
            let g = (p[1] as f32 * (1.0 - shade) + 9.0 * shade).round() as u8;
            let b = (p[2] as f32 * (1.0 - shade) + 11.0 * shade).round() as u8;
            *p = image::Rgba([b, g, r, 255]);
        }
    }

    let (decoded_bytes, gpu_texture_bytes) = image_byte_accounting(&img);
    Ok((img, decoded_bytes, gpu_texture_bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn lru_cache_evicts_least_recently_used_and_queues_gpu_drops() {
        // Each 64x64 BGRA image = 16,384 bytes decoded & GPU. Budget fits exactly 2 images.
        let cache = SharedImageCache::new(32_768, 32_768);
        let mk = |v: u8| RgbaImage::from_pixel(64, 64, Rgba([v, v, v, 255]));

        cache.insert_bgra("a".into(), mk(1));
        cache.insert_bgra("b".into(), mk(2));
        assert_eq!(cache.stats().entry_count, 2);
        assert_eq!(cache.stats().evictions, 0);

        // Touch "a" by updating its timestamp via lookup-equivalent insert or direct inner check:
        {
            let mut g = cache.inner.lock().unwrap();
            let seq = g.next_seq();
            g.entries.get_mut("a").unwrap().last_used = seq;
        }

        // Inserting "c" must evict "b" (oldest) and keep "a" + "c".
        cache.insert_bgra("c".into(), mk(3));
        let stats = cache.stats();
        assert_eq!(stats.entry_count, 2);
        assert_eq!(stats.evictions, 1);
        assert!(stats.decoded_bytes <= 32_768);
        assert!(stats.gpu_texture_bytes <= 32_768);

        let dropped = cache.take_evicted_gpu_images();
        assert_eq!(dropped.len(), 1);
        assert!(cache.take_evicted_gpu_images().is_empty());

        let g = cache.inner.lock().unwrap();
        assert!(g.entries.contains_key("a"));
        assert!(!g.entries.contains_key("b"));
        assert!(g.entries.contains_key("c"));
    }

    #[test]
    fn failure_set_is_bounded() {
        let cache = SharedImageCache::new(1024 * 1024, 1024 * 1024);
        {
            let mut g = cache.inner.lock().unwrap();
            for i in 0..(MAX_FAILED_URLS + 10) {
                g.record_failure(format!("https://example.invalid/{i}.png"));
            }
        }
        assert!(cache.stats().failed_count <= MAX_FAILED_URLS);
    }
}
