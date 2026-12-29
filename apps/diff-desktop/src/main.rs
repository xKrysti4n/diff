#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;
use std::sync::Arc;

use diff_desktop::assets::{DiffAssets, load_fonts};
use diff_desktop::data::{DesktopBackend, LocalCoreDataService, ViewStyle};
use diff_desktop::image_cache::{
    DEFAULT_MAX_DECODED_BYTES, DEFAULT_MAX_GPU_BYTES, SharedImageCache,
};
use diff_desktop::models::AppTab;
use diff_desktop::shell::DiffDesktopShell;
use diff_desktop::theme::apply_obsidian_theme;
use diff_types::ChampionId;
use gpui::prelude::*;
use gpui::{
    App, Application, SharedString, TitlebarOptions, WindowBounds, WindowOptions, bounds, point,
    px, size,
};
use gpui_component::Root;
use gpui_platform_windows::WindowsPlatform;
use tracing::info;

fn parse_window_size() -> (f32, f32) {
    if let Ok(raw) = std::env::var("DIFF_WINDOW_SIZE") {
        let mut parts = raw.split('x');
        if let (Some(w), Some(h)) = (parts.next(), parts.next()) {
            if let (Ok(wf), Ok(hf)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>()) {
                return (wf.clamp(500.0, 3840.0), hf.clamp(400.0, 2160.0));
            }
        }
    }
    (1360.0, 860.0)
}

fn parse_initial_view() -> ViewStyle {
    match std::env::var("DIFF_INITIAL_VIEW")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "table" => ViewStyle::Table,
        _ => ViewStyle::Board,
    }
}

fn parse_initial_tab() -> AppTab {
    match std::env::var("DIFF_INITIAL_TAB")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "champion" | "builds" => AppTab::Champion,
        "draft" => AppTab::Draft,
        "augments" => AppTab::Augments,
        "settings" => AppTab::Settings,
        _ => AppTab::TierList,
    }
}

fn parse_initial_champion() -> Option<ChampionId> {
    std::env::var("DIFF_INITIAL_CHAMPION")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .map(ChampionId)
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "diff_desktop=info,diff_core=info".into()),
        )
        .init();

    let (win_w, win_h) = parse_window_size();
    let initial_tab = parse_initial_tab();
    let initial_view = parse_initial_view();
    let initial_champion = parse_initial_champion();
    info!(
        width = win_w,
        height = win_h,
        ?initial_tab,
        ?initial_view,
        ?initial_champion,
        "Starting diff-desktop (GPUI)"
    );

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to start Tokio runtime");
    let rt_handle = rt.handle().clone();

    let backend: Arc<dyn DesktopBackend> = Arc::new(LocalCoreDataService::new());
    let backend_for_shutdown = Arc::clone(&backend);
    let image_cache = SharedImageCache::new(DEFAULT_MAX_DECODED_BYTES, DEFAULT_MAX_GPU_BYTES);

    let platform = Rc::new(WindowsPlatform::new(false).expect("failed to init WindowsPlatform"));

    Application::with_platform(platform)
        .with_assets(DiffAssets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            load_fonts(cx);
            apply_obsidian_theme(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds(
                    point(px(60.0), px(40.0)),
                    size(px(win_w), px(win_h)),
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("diff")),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(1040.0), px(680.0))),
                ..Default::default()
            };

            let backend = Arc::clone(&backend);
            let image_cache = Arc::clone(&image_cache);
            let rt_handle = rt_handle.clone();

            cx.spawn(async move |cx| {
                cx.open_window(options, move |window, cx| {
                    let view = cx.new(|cx| {
                        DiffDesktopShell::new(
                            backend,
                            rt_handle,
                            image_cache,
                            initial_tab,
                            initial_view,
                            initial_champion,
                            None,
                            window,
                            cx,
                        )
                    });
                    cx.new(|cx| Root::new(view, window, cx))
                })
                .await?;
                Ok::<_, anyhow::Error>(())
            })
            .detach();
        });

    backend_for_shutdown.shutdown_overlay_sync();
}
