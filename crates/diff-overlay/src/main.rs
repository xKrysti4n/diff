#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ipc_client;
mod renderer_d3d11;
mod state;
mod vision;
mod widgets;
mod win32;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Result;
use diff_types::{AppPhase, OverlayCommand, OverlaySelectedAugment};
use egui_winit::egui;
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::PhysicalSize;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(windows)]
use egui_winit::winit::platform::windows::WindowAttributesExtWindows;
use egui_winit::winit::window::{Window, WindowAttributes, WindowId, WindowLevel};
use tracing::{error, info};

use crate::renderer_d3d11::D3d11OverlayRenderer;
use crate::state::{AugmentBannerPlacement, OverlayEvent, OverlayState};
use crate::vision::{AugmentCandidate, SharedVisionContext, SharedVisionState, normalize_name};
use crate::widgets::augment_cards_widget::AugmentCardsWidget;
use crate::widgets::augment_widget::AugmentWidget;
use crate::widgets::build_widget::BuildWidget;
use crate::widgets::champ_select_widget::ChampSelectWidget;
use crate::widgets::status_bar::StatusBarWidget;
use crate::widgets::{OverlayWidget, configure_theme};

struct GpuState {
    renderer: D3d11OverlayRenderer,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
}

impl GpuState {
    fn new(window: &Window) -> Result<Self> {
        let size = window.inner_size();
        let scale_factor = window.scale_factor();
        let renderer = D3d11OverlayRenderer::new(window, size.width, size.height)?;

        let egui_ctx = egui::Context::default();
        configure_theme(&egui_ctx);

        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(scale_factor as f32),
            None,
            None,
        );

        Ok(Self {
            renderer,
            egui_ctx,
            egui_state,
        })
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.renderer.resize(new_size.width, new_size.height);
        }
    }

    fn clear_hidden_and_trim(&mut self) {
        self.renderer.clear_transparent();
        self.renderer.trim_memory();
    }

    fn render(
        &mut self,
        window: &Window,
        state: &mut OverlayState,
        widgets: &mut [Box<dyn OverlayWidget>],
    ) -> Option<Duration> {
        if !state.is_visible() {
            self.clear_hidden_and_trim();
            return None;
        }

        // Sample live Win32 coordinates right before building this frame so fast
        // window drags never render stale queued coordinates.
        let (live_client, live_game) = win32::sample_tracked_bounds();
        if live_client.is_some() || state.league_client_bounds.is_some() {
            state.league_client_bounds = live_client;
        }
        if live_game.is_some() || state.league_game_bounds.is_some() {
            state.league_game_bounds = live_game;
        }

        let raw_input = self.egui_state.take_egui_input(window);
        let mut full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
            for widget in widgets.iter_mut() {
                widget.ui(ctx, state);
            }
        });

        self.egui_state
            .handle_platform_output(window, full_output.platform_output);

        let paint_jobs = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.renderer.update_texture(*id, delta);
            }
        }

        self.renderer
            .render(&paint_jobs, full_output.pixels_per_point);

        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        full_output.textures_delta.clear();

        full_output
            .viewport_output
            .values()
            .map(|v| v.repaint_delay)
            .min()
            .filter(|d| *d < Duration::from_secs(5))
    }
}

struct OverlayApp {
    window: Option<Arc<Window>>,
    gpu: Option<GpuState>,
    state: OverlayState,
    vision_ctx: SharedVisionContext,
    widgets: Vec<Box<dyn OverlayWidget>>,
    next_repaint: Option<Instant>,
    surface_cleared_hidden: bool,
    consecutive_zero_repaints: u8,
}

impl OverlayApp {
    fn new(vision_ctx: SharedVisionContext) -> Self {
        let mut state = OverlayState::default();
        if std::env::var("DIFF_OVERLAY_START_PINNED").as_deref() == Ok("1") {
            state.pinned = true;
        }
        Self {
            window: None,
            gpu: None,
            state,
            vision_ctx,
            next_repaint: None,
            surface_cleared_hidden: true,
            consecutive_zero_repaints: 0,
            widgets: vec![
                Box::new(StatusBarWidget),
                Box::new(BuildWidget),
                Box::new(AugmentWidget),
                Box::new(AugmentCardsWidget::default()),
                Box::new(ChampSelectWidget::default()),
            ],
        }
    }

    fn ensure_gpu_initialized(&mut self) -> bool {
        if self.gpu.is_some() {
            return true;
        }
        let Some(ref window) = self.window else {
            return false;
        };
        match GpuState::new(window) {
            Ok(gpu) => {
                self.gpu = Some(gpu);
                self.surface_cleared_hidden = false;
                true
            }
            Err(err) => {
                error!(error = %err, "Failed to initialize D3D11 overlay renderer");
                false
            }
        }
    }

    fn sync_vision_bounds(&self) {
        if let Ok(mut guard) = self.vision_ctx.ctx.lock() {
            guard.game_bounds = self.state.league_game_bounds;
            if guard.should_scan() {
                self.vision_ctx.wakeup.notify_one();
            }
        }
    }

    fn sync_vision_context(&self) {
        if let Ok(mut guard) = self.vision_ctx.ctx.lock() {
            guard.phase = self.state.payload.snapshot.phase;
            guard.mode = self
                .state
                .payload
                .snapshot
                .live_game
                .as_ref()
                .map(|g| g.mode)
                .or_else(|| self.state.payload.snapshot.draft.as_ref().map(|d| d.mode));
            guard.mock_mode = self.state.payload.snapshot.mock_mode;
            guard.game_bounds = self.state.league_game_bounds;
            guard.candidates = self
                .state
                .payload
                .augments
                .iter()
                .flat_map(|a| {
                    std::iter::once(AugmentCandidate {
                        id: a.id,
                        norm_name: normalize_name(&a.name),
                    })
                    .chain(a.aliases.iter().map(move |alias| {
                        AugmentCandidate {
                            id: a.id,
                            norm_name: normalize_name(alias),
                        }
                    }))
                })
                .collect();
            if guard.should_scan() {
                self.vision_ctx.wakeup.notify_one();
            }
        }
    }

    fn release_match_resources(&mut self) {
        self.state.picked_augments.clear();
        self.state.live_detected_slots.clear();
        for widget in &mut self.widgets {
            widget.on_match_ended();
        }
        if let Some(ref gpu) = self.gpu {
            gpu.renderer.trim_memory();
        }
    }

    fn sync_click_through(&self) {
        if let Some(ref window) = self.window {
            win32::apply_overlay_styles(window, self.state.click_through);
            window.request_redraw();
        }
    }

    fn request_redraw(&mut self) {
        self.consecutive_zero_repaints = 0;
        if let Some(ref window) = self.window {
            window.request_redraw();
        }
    }
}

impl ApplicationHandler<OverlayEvent> for OverlayApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let monitor_size = event_loop
            .primary_monitor()
            .map(|m| m.size())
            .unwrap_or(PhysicalSize::new(1920, 1080));

        let attrs = WindowAttributes::default()
            .with_title("diff-overlay")
            .with_decorations(false)
            .with_transparent(true)
            .with_active(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(monitor_size)
            .with_position(egui_winit::winit::dpi::PhysicalPosition::new(0, 0));

        #[cfg(windows)]
        let attrs = attrs
            .with_no_redirection_bitmap(true)
            .with_skip_taskbar(true);

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(err) => {
                error!(error = %err, "Failed to create overlay window");
                event_loop.exit();
                return;
            }
        };

        win32::apply_overlay_styles(&window, self.state.click_through);
        self.window = Some(window);

        // Lazy GPU initialization: if hidden at startup, defer D3D11 device, DirectComposition
        // swapchain, and font loading until the overlay actually becomes visible.
        if self.state.is_visible() {
            if !self.ensure_gpu_initialized() {
                event_loop.exit();
                return;
            }
            self.request_redraw();
        } else {
            info!("diff-overlay ready (lazy D3D11 renderer deferred until first show)");
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: OverlayEvent) {
        match event {
            OverlayEvent::IpcConnectionChanged(connected) => {
                self.state.ipc_connected = connected;
                if self.state.is_visible() {
                    self.request_redraw();
                }
            }
            OverlayEvent::TabHeld(held) => {
                if self.state.tab_held != held {
                    self.state.tab_held = held;
                    self.request_redraw();
                }
            }
            OverlayEvent::HotkeyTogglePin => {
                self.state.pinned = !self.state.pinned;
                self.request_redraw();
            }
            OverlayEvent::HotkeyToggleClickThrough => {
                self.state.click_through = !self.state.click_through;
                self.sync_click_through();
            }
            OverlayEvent::HotkeyFocusAugments => {
                self.state.pinned = true;
                self.state.click_through = false;
                self.state.focus_augment_search = true;
                self.sync_click_through();
            }
            OverlayEvent::HotkeyTogglePlacement => {
                self.state.banner_placement = match self.state.banner_placement {
                    AugmentBannerPlacement::OnCard => AugmentBannerPlacement::AboveCard,
                    AugmentBannerPlacement::AboveCard => AugmentBannerPlacement::OnCard,
                };
                if self.state.is_visible() {
                    self.request_redraw();
                }
            }
            OverlayEvent::ClientWindowUpdated {
                league_client,
                league_game,
            } => {
                let was_visible = self.state.is_visible();
                self.state.league_client_bounds = league_client;
                self.state.league_game_bounds = league_game;
                self.sync_vision_bounds();
                if was_visible || self.state.is_visible() {
                    self.request_redraw();
                }
            }
            OverlayEvent::LiveAugmentsDetected { slots } => {
                self.state.live_detected_slots = slots;
                self.request_redraw();
            }
            OverlayEvent::LiveAugmentsCleared { picked_slot } => {
                if let Some(slot_idx) = picked_slot
                    && let Some(aug_id) = self
                        .state
                        .live_detected_slots
                        .get(slot_idx)
                        .copied()
                        .flatten()
                    && self.state.picked_augments.len() < 4
                    && !self.state.picked_augments.iter().any(|a| a.id == aug_id)
                    && let Some(entry) = self.state.payload.augments.iter().find(|a| a.id == aug_id)
                {
                    self.state.picked_augments.push(OverlaySelectedAugment {
                        id: entry.id,
                        name: entry.name.clone(),
                        rarity: entry.rarity,
                    });
                }
                self.state.live_detected_slots.clear();
                self.request_redraw();
            }
            OverlayEvent::Command(cmd) => match cmd {
                OverlayCommand::SyncState(snap) => {
                    let was_visible = self.state.is_visible();
                    if matches!(snap.phase, AppPhase::Disconnected | AppPhase::ChampSelect) {
                        self.release_match_resources();
                    }
                    self.state.payload.snapshot = *snap;
                    self.sync_vision_context();
                    if was_visible || self.state.is_visible() {
                        self.request_redraw();
                    }
                }
                OverlayCommand::SyncPayload(payload) => {
                    let was_visible = self.state.is_visible();
                    if matches!(
                        payload.snapshot.phase,
                        AppPhase::Disconnected | AppPhase::ChampSelect
                    ) {
                        self.release_match_resources();
                    }
                    if payload.snapshot.phase != AppPhase::ChampSelect {
                        self.state.selected_bench_idx = None;
                    }
                    self.state.payload = *payload;
                    self.sync_vision_context();
                    if was_visible || self.state.is_visible() {
                        self.request_redraw();
                    }
                }
                OverlayCommand::ToggleVisibility => {
                    self.state.pinned = !self.state.pinned;
                    self.request_redraw();
                }
                OverlayCommand::ToggleClickThrough => {
                    self.state.click_through = !self.state.click_through;
                    self.sync_click_through();
                }
                OverlayCommand::FocusAugmentSearch => {
                    self.state.pinned = true;
                    self.state.click_through = false;
                    self.state.focus_augment_search = true;
                    self.sync_click_through();
                }
                OverlayCommand::Shutdown => {
                    if let Ok(mut guard) = self.vision_ctx.ctx.lock() {
                        guard.shutdown = true;
                        self.vision_ctx.wakeup.notify_all();
                    }
                    event_loop.exit();
                }
            },
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if matches!(event, WindowEvent::CloseRequested) {
            event_loop.exit();
            return;
        }

        let visible = self.state.is_visible();
        if !matches!(event, WindowEvent::RedrawRequested)
            && visible
            && let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu)
        {
            let response = gpu.egui_state.on_window_event(window, &event);
            if response.repaint {
                self.consecutive_zero_repaints = 0;
                window.request_redraw();
            }
        }

        match event {
            WindowEvent::Resized(new_size) => {
                if let Some(ref mut gpu) = self.gpu {
                    gpu.resize(new_size);
                    self.surface_cleared_hidden = false;
                }
                if visible {
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if !visible {
                    self.next_repaint = None;
                    if !self.surface_cleared_hidden {
                        if let Some(ref mut gpu) = self.gpu {
                            gpu.clear_hidden_and_trim();
                        }
                        self.surface_cleared_hidden = true;
                    }
                    event_loop.set_control_flow(ControlFlow::Wait);
                    return;
                }

                if !self.ensure_gpu_initialized() {
                    event_loop.exit();
                    return;
                }

                let (Some(window), Some(gpu)) = (&self.window, &mut self.gpu) else {
                    return;
                };
                self.surface_cleared_hidden = false;

                if let Some(delay) = gpu.render(window, &mut self.state, &mut self.widgets) {
                    if delay.is_zero() {
                        // Allow up to 3 immediate egui layout-settling passes, then stop spinning
                        // so a static pinned HUD idles at ~0% CPU instead of 100% of a core.
                        if self.consecutive_zero_repaints < 3 {
                            self.consecutive_zero_repaints += 1;
                            let deadline = Instant::now() + Duration::from_millis(8);
                            self.next_repaint = Some(deadline);
                            event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                        } else {
                            self.next_repaint = None;
                            event_loop.set_control_flow(ControlFlow::Wait);
                        }
                    } else {
                        self.consecutive_zero_repaints = 0;
                        let deadline = Instant::now() + delay.max(Duration::from_millis(8));
                        self.next_repaint = Some(deadline);
                        event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                    }
                } else {
                    self.consecutive_zero_repaints = 0;
                    self.next_repaint = None;
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self.next_repaint {
            if Instant::now() >= deadline {
                self.next_repaint = None;
                if let Some(ref window) = self.window {
                    window.request_redraw();
                }
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
        }
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "diff_overlay=info,diff_ipc=info".into()),
        )
        .init();

    let event_loop = EventLoop::<OverlayEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy = event_loop.create_proxy();
    let vision_ctx: SharedVisionContext = SharedVisionState::new();
    win32::spawn_global_hotkeys(proxy.clone());
    win32::spawn_window_tracker(proxy.clone());
    vision::spawn_augment_scanner(vision_ctx.clone(), proxy.clone());
    ipc_client::spawn_ipc_listener(proxy);

    let mut app = OverlayApp::new(vision_ctx);
    event_loop.run_app(&mut app)?;
    Ok(())
}
