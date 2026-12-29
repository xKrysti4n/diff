#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use diff_service::instance::{DEFAULT_MUTEX_NAME, SingleInstanceGuard};
use diff_service::tray::{TrayAction, spawn_tray};
use diff_service::{ServiceState, run_ui_ipc_server};
use tokio::sync::{mpsc, watch};
use tracing::{info, warn};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "diff_service=info,diff_core=info,diff_league=info".into()),
        )
        .init();

    // Prevent duplicate background service instances
    let mutex_name = std::env::var("DIFF_SERVICE_MUTEX")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_MUTEX_NAME.to_string());
    let _single_instance = match SingleInstanceGuard::try_acquire(&mutex_name) {
        Ok(Some(guard)) => guard,
        Ok(None) => {
            info!("Another diff-service instance is already running; exiting cleanly");
            return;
        }
        Err(err) => {
            warn!(error = %err, "Failed to acquire single-instance mutex; exiting");
            return;
        }
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()
        .expect("failed to start diff-service Tokio runtime");

    rt.block_on(async move {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let state = ServiceState::new(shutdown_tx.clone());

        // Pre-warm static catalog from local cache so the first UI connect is instant
        let warm_state = state.clone();
        tokio::spawn(async move {
            let _ = warm_state.core.initialize_catalog(false).await;
        });

        state.spawn_event_bridge();
        state.spawn_background_watchers();

        // System tray (disabled if DIFF_SERVICE_NO_TRAY=1, e.g. headless benchmarks)
        let (tray_tx, mut tray_rx) = mpsc::unbounded_channel::<TrayAction>();
        let tray_handle = if std::env::var("DIFF_SERVICE_NO_TRAY").as_deref() == Ok("1") {
            None
        } else {
            spawn_tray(tray_tx)
        };

        let tray_state = state.clone();
        tokio::spawn(async move {
            while let Some(action) = tray_rx.recv().await {
                match action {
                    TrayAction::OpenUi => {
                        if let Err(err) = tray_state.open_ui_window() {
                            warn!(error = %err, "Tray OpenUi failed");
                        }
                    }
                    TrayAction::ToggleOverlay => {
                        tray_state.toggle_overlay_process().await;
                    }
                    TrayAction::ExitService => {
                        tray_state.request_shutdown().await;
                        break;
                    }
                }
            }
        });

        let pipe_name = std::env::var("DIFF_UI_PIPE").ok();
        info!(pid = std::process::id(), "diff-service ready");

        #[cfg(windows)]
        {
            run_ui_ipc_server(pipe_name, state.clone(), shutdown_rx.clone()).await;
        }

        #[cfg(not(windows))]
        {
            let _ = (pipe_name, shutdown_rx.changed().await);
        }

        let _ = state.stop_overlay().await;
        for _ in 0..10 {
            if state.connected_ui_clients() == 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(15)).await;
        }
        if let Some(handle) = tray_handle {
            handle.shutdown();
        }
        info!("diff-service exited cleanly");
    });
}
