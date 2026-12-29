#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ipc_client;
mod state;
mod vision;
mod widgets;
mod win32;

use std::sync::{Arc, Mutex};

use anyhow::Result;
use diff_types::{AppPhase, OverlayCommand, OverlaySelectedAugment};
use egui_wgpu::wgpu::{self, CompositeAlphaMode};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use egui_winit::egui;
use egui_winit::winit::application::ApplicationHandler;
use egui_winit::winit::dpi::PhysicalSize;
use egui_winit::winit::event::WindowEvent;
use egui_winit::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
#[cfg(windows)]
use egui_winit::winit::platform::windows::WindowAttributesExtWindows;
use egui_winit::winit::window::{Window, WindowAttributes, WindowId, WindowLevel};
use tracing::{error, info, warn};

use crate::state::{AugmentBannerPlacement, OverlayEvent, OverlayState};
use crate::vision::{normalize_name, AugmentCandidate, SharedVisionContext, VisionContext};
use crate::widgets::augment_cards_widget::AugmentCardsWidget;
use crate::widgets::augment_widget::AugmentWidget;
use crate::widgets::build_widget::BuildWidget;
use crate::widgets::champ_select_widget::ChampSelectWidget;
use crate::widgets::status_bar::StatusBarWidget;
use crate::widgets::{configure_theme, OverlayWidget};

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: Renderer,
}

impl GpuState {
    fn try_create_gpu(
        window: Arc<Window>,
        backends: wgpu::Backends,
        dxgi_from_visual: bool,
        power: wgpu::PowerPreference,
        label: &str,
    ) -> Result<(
        wgpu::Surface<'static>,
        wgpu::Adapter,
        wgpu::Device,
        wgpu::Queue,
    )> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = backends;
        #[cfg(windows)]
        if dxgi_from_visual {
            desc.backend_options.dx12.presentation_system =
                wgpu::Dx12SwapchainKind::DxgiFromVisual;
        }
        let instance = wgpu::Instance::new(desc);
        let surface = instance
            .create_surface(window)
            .map_err(|e| anyhow::anyhow!("[{label}] create_surface failed: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: power,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(|e| anyhow::anyhow!("[{label}] request_adapter failed: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("diff-overlay-device"),
            ..Default::default()
        }))
        .map_err(|e| anyhow::anyhow!("[{label}] request_device failed: {e}"))?;
        Ok((surface, adapter, device, queue))
    }

    fn new(window: Arc<Window>) -> Result<Self> {
        let size = window.inner_size();
        let scale_factor = window.scale_factor();
        info!(
            width = size.width,
            height = size.height,
            scale_factor,
            "Initializing wgpu overlay renderer"
        );

        #[cfg(windows)]
        let attempts: &[(&str, wgpu::Backends, bool, wgpu::PowerPreference)] = &[
            (
                "DX12+DxgiFromVisual+LowPower",
                wgpu::Backends::DX12,
                true,
                wgpu::PowerPreference::LowPower,
            ),
            (
                "DX12+DxgiFromVisual+HighPerf",
                wgpu::Backends::DX12,
                true,
                wgpu::PowerPreference::HighPerformance,
            ),
            (
                "DX12+DefaultSwapchain",
                wgpu::Backends::DX12,
                false,
                wgpu::PowerPreference::None,
            ),
            (
                "PRIMARY+Fallback",
                wgpu::Backends::PRIMARY,
                false,
                wgpu::PowerPreference::None,
            ),
        ];
        #[cfg(not(windows))]
        let attempts: &[(&str, wgpu::Backends, bool, wgpu::PowerPreference)] = &[(
            "PRIMARY",
            wgpu::Backends::PRIMARY,
            false,
            wgpu::PowerPreference::None,
        )];

        let mut last_err = None;
        let mut chosen = None;
        for &(label, backends, dxgi_visual, power) in attempts {
            match Self::try_create_gpu(window.clone(), backends, dxgi_visual, power, label) {
                Ok(res) => {
                    info!(attempt = label, "Selected GPU backend");
                    chosen = Some(res);
                    break;
                }
                Err(err) => {
                    warn!(attempt = label, error = %err, "GPU backend attempt failed, trying fallback");
                    last_err = Some(err);
                }
            }
        }

        let (surface, adapter, device, queue) = chosen.ok_or_else(|| {
            last_err.unwrap_or_else(|| anyhow::anyhow!("No compatible GPU adapter found"))
        })?;

        let adapter_info = adapter.get_info();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let alpha_mode = if caps.alpha_modes.contains(&CompositeAlphaMode::PreMultiplied) {
            CompositeAlphaMode::PreMultiplied
        } else if caps.alpha_modes.contains(&CompositeAlphaMode::PostMultiplied) {
            CompositeAlphaMode::PostMultiplied
        } else {
            caps.alpha_modes[0]
        };

        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        info!(
            adapter = %adapter_info.name,
            backend = ?adapter_info.backend,
            driver = %adapter_info.driver,
            ?format,
            ?alpha_mode,
            ?present_mode,
            available_alpha_modes = ?caps.alpha_modes,
            "Configured overlay swapchain"
        );

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &surface_config);

        let egui_ctx = egui::Context::default();
        configure_theme(&egui_ctx);

        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(scale_factor as f32),
            None,
            None,
        );

        let egui_renderer = Renderer::new(&device, format, RendererOptions::default());

        Ok(Self {
            window,
            surface,
            device,
            queue,
            surface_config,
            egui_ctx,
            egui_state,
            egui_renderer,
        })
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.surface_config.width = new_size.width;
            self.surface_config.height = new_size.height;
            self.surface.configure(&self.device, &self.surface_config);
        }
    }

    fn render(
        &mut self,
        state: &mut OverlayState,
        widgets: &mut [Box<dyn OverlayWidget>],
    ) -> Option<std::time::Duration> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            _ => return None,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // When hidden, submit a single empty transparent clear pass (0 egui work, 0 ShowWindow calls)
        if !state.is_visible() {
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("diff-overlay-clear-encoder"),
                });
            {
                let _rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("diff-overlay-clear-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    occlusion_query_set: None,
                    timestamp_writes: None,
                    multiview_mask: None,
                });
            }
            self.queue.submit(Some(encoder.finish()));
            self.queue.present(frame);
            return None;
        }

        // Sample the exact live Win32 coordinates right before building this frame so fast
        // window drags never render stale coordinates queued from earlier in the frame.
        let (live_client, live_game) = win32::sample_tracked_bounds();
        if live_client.is_some() || state.league_client_bounds.is_some() {
            state.league_client_bounds = live_client;
        }
        if live_game.is_some() || state.league_game_bounds.is_some() {
            state.league_game_bounds = live_game;
        }

        let raw_input = self.egui_state.take_egui_input(&self.window);
        let mut full_output = self.egui_ctx.run_pass(raw_input, |ctx| {
            for widget in widgets.iter_mut() {
                widget.ui(ctx, state);
            }
        });

        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);

        let paint_jobs = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);

        let screen_descriptor = ScreenDescriptor {
            size_in_pixels: [self.surface_config.width, self.surface_config.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        for (id, deltas) in &full_output.textures_delta.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(&self.device, &self.queue, *id, delta);
            }
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("diff-overlay-encoder"),
            });

        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("diff-overlay-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });
            self.egui_renderer.render(
                &mut rpass.forget_lifetime(),
                &paint_jobs,
                &screen_descriptor,
            );
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
        full_output.textures_delta.clear();

        full_output
            .viewport_output
            .values()
            .map(|v| v.repaint_delay)
            .min()
            .filter(|d| *d < std::time::Duration::from_secs(5))
    }
}

struct OverlayApp {
    gpu: Option<GpuState>,
    state: OverlayState,
    vision_ctx: SharedVisionContext,
    widgets: Vec<Box<dyn OverlayWidget>>,
    next_repaint: Option<std::time::Instant>,
}

impl OverlayApp {
    fn new(vision_ctx: SharedVisionContext) -> Self {
        Self {
            gpu: None,
            state: OverlayState::default(),
            vision_ctx,
            next_repaint: None,
            widgets: vec![
                Box::new(StatusBarWidget),
                Box::new(BuildWidget),
                Box::new(AugmentWidget),
                Box::new(AugmentCardsWidget::default()),
                Box::new(ChampSelectWidget::default()),
            ],
        }
    }

    fn sync_vision_bounds(&self) {
        if let Ok(mut guard) = self.vision_ctx.lock() {
            guard.game_bounds = self.state.league_game_bounds;
        }
    }

    fn sync_vision_context(&self) {
        if let Ok(mut guard) = self.vision_ctx.lock() {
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
                    .chain(a.aliases.iter().map(move |alias| AugmentCandidate {
                        id: a.id,
                        norm_name: normalize_name(alias),
                    }))
                })
                .collect();
        }
    }

    fn sync_click_through(&self) {
        if let Some(ref gpu) = self.gpu {
            win32::apply_overlay_styles(&gpu.window, self.state.click_through);
            gpu.window.request_redraw();
        }
    }

    fn request_redraw(&self) {
        if let Some(ref gpu) = self.gpu {
            gpu.window.request_redraw();
        }
    }
}

impl ApplicationHandler<OverlayEvent> for OverlayApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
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

        match GpuState::new(window) {
            Ok(gpu) => {
                gpu.window.request_redraw();
                self.gpu = Some(gpu);
                info!("Native wgpu + egui overlay initialized (zero-ShowWindow mode)");
            }
            Err(err) => {
                error!(error = %err, "Failed to initialize wgpu overlay renderer");
                event_loop.exit();
            }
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
                    // Pure GPU clear/draw redraw — zero ShowWindow/SetWindowPos calls!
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
                if let Some(slot_idx) = picked_slot {
                    if let Some(aug_id) = self
                        .state
                        .live_detected_slots
                        .get(slot_idx)
                        .copied()
                        .flatten()
                    {
                        if self.state.picked_augments.len() < 4
                            && !self.state.picked_augments.iter().any(|a| a.id == aug_id)
                        {
                            if let Some(entry) =
                                self.state.payload.augments.iter().find(|a| a.id == aug_id)
                            {
                                self.state.picked_augments.push(OverlaySelectedAugment {
                                    id: entry.id,
                                    name: entry.name.clone(),
                                    rarity: entry.rarity,
                                });
                            }
                        }
                    }
                }
                self.state.live_detected_slots.clear();
                self.request_redraw();
            }
            OverlayEvent::Command(cmd) => match cmd {
                OverlayCommand::SyncState(snap) => {
                    let was_visible = self.state.is_visible();
                    if matches!(snap.phase, AppPhase::Disconnected | AppPhase::ChampSelect) {
                        self.state.picked_augments.clear();
                        self.state.live_detected_slots.clear();
                    }
                    self.state.payload.snapshot = snap;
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
                        self.state.picked_augments.clear();
                        self.state.live_detected_slots.clear();
                    }
                    if payload.snapshot.phase != AppPhase::ChampSelect {
                        self.state.selected_bench_idx = None;
                    }
                    self.state.payload = payload;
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
        let Some(ref mut gpu) = self.gpu else {
            return;
        };

        let response = gpu.egui_state.on_window_event(&gpu.window, &event);
        if response.repaint {
            gpu.window.request_redraw();
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                gpu.resize(new_size);
                gpu.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Some(delay) = gpu.render(&mut self.state, &mut self.widgets) {
                    let deadline = std::time::Instant::now() + delay;
                    self.next_repaint = Some(deadline);
                    event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
                } else {
                    self.next_repaint = None;
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(deadline) = self.next_repaint {
            if std::time::Instant::now() >= deadline {
                self.next_repaint = None;
                self.request_redraw();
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
    let vision_ctx: SharedVisionContext = Arc::new(Mutex::new(VisionContext::default()));
    win32::spawn_global_hotkeys(proxy.clone());
    win32::spawn_window_tracker(proxy.clone());
    vision::spawn_augment_scanner(vision_ctx.clone(), proxy.clone());
    ipc_client::spawn_ipc_listener(proxy);

    let mut app = OverlayApp::new(vision_ctx);
    event_loop.run_app(&mut app)?;
    Ok(())
}
