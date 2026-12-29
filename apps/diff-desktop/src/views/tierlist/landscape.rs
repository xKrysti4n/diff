//! Isolated GPUI entity for the unified, seamless `800x382` animated Patyna Tier List landscape.
//!
//! Architecture:
//! - One static `1600x764` backdrop image (built once per civil minute) renders the full seamless
//!   canvas across the masthead AND both left/right margins (sky, sun/moon, all 4 mountain layers,
//!   all 3 fortresses, both hanging bridges, layered pines, Bayer fades, and staggered civil-time
//!   tower window lights on all 5 towers).
//! - One live `960x164` animated top strip (`x = 320..800, y = 0..82`) is composited at ~15 FPS
//!   off the GPUI render thread and placed at the exact matching coordinate rectangle with zero
//!   edge discontinuity (stars, two-depth clouds, periodic bird flock, 18-row rippled lake
//!   reflections, header tower lights, and header fireflies).
//! - A lightweight `gpui::canvas` paints the 12 drifting side-forest fireflies after dusk directly
//!   in the same `800x382` coordinate space without re-uploading the `1600x764` backdrop.
//! - Keeping this animation loop inside its own GPUI entity ensures `DiffDesktopShell` and the
//!   Tier List board/table are never invalidated or rebuilt during scenery motion.

use std::sync::Arc;
use std::time::{Duration, Instant};

use diff_graphics::{
    PATYNA_ANIM_H, PATYNA_ANIM_W, PATYNA_ANIM_X, PATYNA_FULL_H, PATYNA_FULL_W, PatynaEffects,
    PatynaPreparedScene,
};
use diff_ui::c_alpha;
use gpui::prelude::*;
use gpui::{
    Bounds, Context, ObjectFit, Pixels, RenderImage, Window, canvas, div, fill, img, point, px,
    size,
};

use crate::tray::{is_window_visible_and_not_minimized, prefers_reduced_motion};

const PATYNA_FRAME_INTERVAL_MS: u64 = 67; // ~15 updates/s matching docs/patyna.md
const PATYNA_MAX_DT_SECS: f64 = 0.2;
const PATYNA_MIN_CANVAS_W: f32 = 1200.0;

#[derive(Debug, Clone, Copy)]
pub struct PatynaBackdropGeometry {
    pub canvas_left: f32,
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub scale: f32,
    pub mast_h: f32,
}

/// Computes the exact placement of the unified `800x382` Patyna canvas and masthead height for a
/// given viewport width so the framed `.board` card sits cleanly below the 18-row lake (`y = 76`).
pub fn patyna_backdrop_geometry(vp_w: f32) -> PatynaBackdropGeometry {
    let canvas_w = vp_w.max(PATYNA_MIN_CANVAS_W);
    let scale = canvas_w / PATYNA_FULL_W as f32;
    let canvas_h = PATYNA_FULL_H as f32 * scale;
    let canvas_left = vp_w - canvas_w;
    let mast_h = (76.0 * scale).round();
    PatynaBackdropGeometry {
        canvas_left,
        canvas_w,
        canvas_h,
        scale,
        mast_h,
    }
}

pub fn pinned_motion_secs_from_env() -> Option<f64> {
    std::env::var("DIFF_SCENE_MOTION_SECS")
        .ok()
        .and_then(|raw| raw.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
}

/// Dedicated GPUI view owning the unified Patyna backdrop (`1600x764` static + `960x164` live
/// animated top strip + side-forest fireflies) and its bounded ~15 FPS motion scheduler.
pub struct PatynaBackdropView {
    prepared: Arc<PatynaPreparedScene>,
    effects: PatynaEffects,
    full_backdrop: Arc<RenderImage>,
    anim_strip: Arc<RenderImage>,
    pending_drops: Vec<Arc<RenderImage>>,
    motion_secs: f64,
    pinned_motion_secs: Option<f64>,
    reduced_motion: bool,
    active: bool,
    raw_hwnd: isize,
    rt: tokio::runtime::Handle,
    timer_gen: u64,
}

impl PatynaBackdropView {
    pub fn new(
        prepared: Arc<PatynaPreparedScene>,
        raw_hwnd: isize,
        rt: tokio::runtime::Handle,
    ) -> Self {
        let pinned = pinned_motion_secs_from_env();
        let reduced = prefers_reduced_motion();
        let initial_secs = pinned.unwrap_or(0.0);
        let effects = PatynaEffects::ALL;
        let full_backdrop = prepared.build_full_backdrop_image(effects);
        let anim_strip = prepared.build_anim_strip_image(initial_secs, effects);
        Self {
            prepared,
            effects,
            full_backdrop,
            anim_strip,
            pending_drops: Vec::new(),
            motion_secs: initial_secs,
            pinned_motion_secs: pinned,
            reduced_motion: reduced,
            active: false,
            raw_hwnd,
            rt,
            timer_gen: 0,
        }
    }

    pub fn current_motion_secs(&self) -> f64 {
        self.motion_secs
    }

    /// Replaces the civil-time prepared scene (called once per civil minute or on resume / clock
    /// jump), rebuilding both the static `1600x764` full backdrop and the `960x164` animated strip.
    pub fn set_prepared(&mut self, prepared: Arc<PatynaPreparedScene>, cx: &mut Context<Self>) {
        let next_full = prepared.build_full_backdrop_image(self.effects);
        let next_strip = prepared.build_anim_strip_image(self.motion_secs, self.effects);
        self.prepared = prepared;
        let old_full = std::mem::replace(&mut self.full_backdrop, next_full);
        let old_strip = std::mem::replace(&mut self.anim_strip, next_strip);
        self.pending_drops.push(old_full);
        self.pending_drops.push(old_strip);
        cx.notify();
    }

    /// Reconciles whether the ~15 FPS motion loop should be active based on active tab,
    /// window visibility/minimization, reduced-motion preference, and pinned test clock.
    pub fn sync_activity(&mut self, on_tierlist: bool, window: &Window, cx: &mut Context<Self>) {
        self.reduced_motion = prefers_reduced_motion();
        let visible = is_window_visible_and_not_minimized(self.raw_hwnd);
        let should_run =
            on_tierlist && visible && !self.reduced_motion && self.pinned_motion_secs.is_none();

        if should_run && !self.active {
            self.active = true;
            self.timer_gen = self.timer_gen.wrapping_add(1);
            let gen_id = self.timer_gen;
            self.spawn_motion_loop(gen_id, window, cx);
        } else if !should_run && self.active {
            self.active = false;
            self.timer_gen = self.timer_gen.wrapping_add(1);
        }
    }

    fn spawn_motion_loop(&self, gen_id: u64, window: &Window, cx: &mut Context<Self>) {
        let rt = self.rt.clone();
        let raw_hwnd = self.raw_hwnd;
        let window_handle = window.window_handle();

        cx.spawn(async move |this, cx| {
            let mut last_tick = Instant::now();
            loop {
                if rt
                    .spawn(async move {
                        tokio::time::sleep(Duration::from_millis(PATYNA_FRAME_INTERVAL_MS)).await;
                    })
                    .await
                    .is_err()
                {
                    break;
                }

                // Pause without waking GPUI if minimized or hidden; window activation restarts it.
                if !is_window_visible_and_not_minimized(raw_hwnd) {
                    let _ = this.update(cx, |view, _| {
                        if view.timer_gen == gen_id {
                            view.active = false;
                            view.timer_gen = view.timer_gen.wrapping_add(1);
                        }
                    });
                    break;
                }

                let now = Instant::now();
                let dt = now
                    .saturating_duration_since(last_tick)
                    .as_secs_f64()
                    .min(PATYNA_MAX_DT_SECS);
                last_tick = now;

                // Snapshot prepared scene & target timestamp on UI thread (cheap Arc clone)
                let snap = this.update(cx, |view, _| {
                    if !view.active || view.timer_gen != gen_id {
                        return None;
                    }
                    let next_secs = view.motion_secs + dt;
                    Some((Arc::clone(&view.prepared), view.effects, next_secs))
                });
                let Ok(Some((prepared, effects, next_secs))) = snap else {
                    break;
                };

                // Composite 960x164 animated strip off the GPUI render path (1 frame in flight)
                let prepared_for_worker = Arc::clone(&prepared);
                let built = rt
                    .spawn_blocking(move || {
                        prepared_for_worker.build_anim_strip_image(next_secs, effects)
                    })
                    .await;
                let Ok(next_strip) = built else {
                    break;
                };

                // Commit only if generation and prepared scene still match (discard stale results)
                let applied = cx.update_window(window_handle, |_, window, cx| {
                    let _ = this.update(cx, |view, cx| {
                        if !view.active || view.timer_gen != gen_id {
                            let _ = window.drop_image(next_strip);
                            return;
                        }
                        if !Arc::ptr_eq(&view.prepared, &prepared) {
                            let _ = window.drop_image(next_strip);
                            return;
                        }
                        view.motion_secs = next_secs;
                        let old = std::mem::replace(&mut view.anim_strip, next_strip);
                        let _ = window.drop_image(old);
                        cx.notify();
                    });
                });
                if applied.is_err() {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Render for PatynaBackdropView {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        for old in self.pending_drops.drain(..) {
            let _ = window.drop_image(old);
        }

        let vp_w = f32::from(window.viewport_size().width);
        let geom = patyna_backdrop_geometry(vp_w);
        let strip_left = geom.canvas_left + PATYNA_ANIM_X as f32 * geom.scale;
        let strip_w = PATYNA_ANIM_W as f32 * geom.scale;
        let strip_h = PATYNA_ANIM_H as f32 * geom.scale;

        let side_fireflies = if self.effects.fireflies && self.prepared.palette.night > 0.08 {
            self.prepared.side_fireflies(self.motion_secs, self.effects)
        } else {
            Vec::new()
        };

        div()
            .relative()
            .size_full()
            .overflow_hidden()
            // 1. Unified 800x382 static backdrop (all 3 fortresses, bridges, mountains, Bayer fades)
            .child(
                div()
                    .absolute()
                    .left(px(geom.canvas_left))
                    .top_0()
                    .w(px(geom.canvas_w))
                    .h(px(geom.canvas_h))
                    .child(
                        img(self.full_backdrop.clone())
                            .size_full()
                            .object_fit(ObjectFit::Fill),
                    ),
            )
            // 2. Live animated top strip (`x = 320..800, y = 0..82`) with stars, clouds, birds,
            //    18-row rippled lake, header tower lights and header fireflies
            .child(
                div()
                    .absolute()
                    .left(px(strip_left))
                    .top_0()
                    .w(px(strip_w))
                    .h(px(strip_h))
                    .child(
                        img(self.anim_strip.clone())
                            .size_full()
                            .object_fit(ObjectFit::Fill),
                    ),
            )
            // 3. Drifting night fireflies over left and right side pine woods
            .when(!side_fireflies.is_empty(), |el| {
                let scale = geom.scale;
                let canvas_left = geom.canvas_left;
                el.child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _cx| {
                                let ox = f32::from(bounds.origin.x) + canvas_left;
                                let oy = f32::from(bounds.origin.y);
                                let pix = scale.max(1.5);

                                for ff in &side_fireflies {
                                    let cx_px = ox + ff.x * scale;
                                    let cy_px = oy + ff.y * scale;
                                    let a = ff.alpha;

                                    window.paint_quad(fill(
                                        Bounds {
                                            origin: point(
                                                px(cx_px - 2.0 * pix),
                                                px(cy_px - 2.0 * pix),
                                            ),
                                            size: size(px(5.0 * pix), px(5.0 * pix)),
                                        },
                                        c_alpha(0xA7FF71, 0.07 * a),
                                    ));
                                    window.paint_quad(fill(
                                        Bounds {
                                            origin: point(px(cx_px - pix), px(cy_px - pix)),
                                            size: size(px(3.0 * pix), px(3.0 * pix)),
                                        },
                                        c_alpha(0x9BFF83, 0.23 * a),
                                    ));
                                    window.paint_quad(fill(
                                        Bounds {
                                            origin: point(px(cx_px), px(cy_px)),
                                            size: size(px(pix), px(pix)),
                                        },
                                        c_alpha(0xEDFFAD, 0.96 * a),
                                    ));
                                }
                            },
                        )
                        .size_full(),
                    ),
                )
            })
    }
}
