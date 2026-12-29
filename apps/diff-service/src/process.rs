use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::Instant;

use diff_ipc::UiEvent;
use diff_types::OverlayCommand;
use tracing::{debug, info, warn};

use crate::{ServiceState, UI_SPAWN_DEBOUNCE};

impl ServiceState {
    pub(crate) fn spawn_ui_debounced(&self) -> Result<(), String> {
        let now = Instant::now();
        {
            let mut last = self
                .last_ui_spawn_at
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = *last
                && now.duration_since(prev) < UI_SPAWN_DEBOUNCE
            {
                debug!("Suppressing duplicate diff-desktop spawn within debounce window");
                return Ok(());
            }
            *last = Some(now);
        }
        if let Err(err) = (self.ui_launcher)() {
            let mut last = self
                .last_ui_spawn_at
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *last = None;
            return Err(err);
        }
        Ok(())
    }

    pub fn is_overlay_running(&self) -> bool {
        self.overlay_running.load(Ordering::Relaxed)
    }

    pub fn is_overlay_click_through(&self) -> bool {
        self.overlay_click_through.load(Ordering::Relaxed)
    }

    pub async fn launch_overlay(&self) -> Result<String, String> {
        let mut guard = self.overlay_child.lock().await;
        if let Some(child) = guard.as_mut()
            && child.try_wait().ok().flatten().is_none()
        {
            self.overlay_running.store(true, Ordering::Relaxed);
            return Ok("Overlay is already running".into());
        }
        let binary = resolve_sibling_exe("diff-overlay");
        let child = Command::new(&binary).spawn().map_err(|e| {
            format!(
                "Failed to launch {} ({e}). Build it first with `cargo build -p diff-overlay`.",
                binary.display()
            )
        })?;
        info!(pid = child.id(), path = %binary.display(), "Launched diff-overlay from diff-service");
        *guard = Some(child);
        self.overlay_running.store(true, Ordering::Relaxed);
        let _ = self.ui_event_tx.send(UiEvent::OverlayStatus {
            running: true,
            click_through: self.is_overlay_click_through(),
        });
        Ok("Launched native diff-overlay".into())
    }

    pub async fn stop_overlay(&self) -> Result<String, String> {
        let _ = self.overlay_tx.send(OverlayCommand::Shutdown);
        let mut guard = self.overlay_child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.overlay_running.store(false, Ordering::Relaxed);
        let _ = self.ui_event_tx.send(UiEvent::OverlayStatus {
            running: false,
            click_through: self.is_overlay_click_through(),
        });
        Ok("Stopped diff-overlay".into())
    }

    pub async fn toggle_overlay_click_through(&self) -> Result<bool, String> {
        let _ = self.overlay_tx.send(OverlayCommand::ToggleClickThrough);
        let next = !self.overlay_click_through.load(Ordering::Relaxed);
        self.overlay_click_through.store(next, Ordering::Relaxed);
        let _ = self.ui_event_tx.send(UiEvent::OverlayStatus {
            running: self.is_overlay_running(),
            click_through: next,
        });
        Ok(next)
    }

    pub async fn toggle_overlay_process(&self) {
        if self.is_overlay_running() {
            let _ = self.stop_overlay().await;
        } else if let Err(err) = self.launch_overlay().await {
            warn!(error = %err, "Failed to toggle overlay from tray");
        }
    }

    pub fn open_ui_window(&self) -> Result<(), String> {
        // User manually opened UI; cancel pending post-match auto-reopen
        self.auto_closed_ui_for_game.store(false, Ordering::SeqCst);
        if self.connected_ui_clients.load(Ordering::SeqCst) > 0 {
            info!("diff-desktop is already connected; focusing existing window");
            let _ = self.ui_event_tx.send(UiEvent::FocusWindow);
            return Ok(());
        }
        self.spawn_ui_debounced()
    }

    pub async fn request_shutdown(&self) {
        if self.shutting_down.swap(true, Ordering::SeqCst) {
            return;
        }
        info!("Shutting down diff-service (overlay + connected UI clients)");
        let _ = self.ui_event_tx.send(UiEvent::ServiceShuttingDown);
        let _ = self.stop_overlay().await;
        let _ = self.shutdown_tx.send(true);
    }
}

pub fn resolve_sibling_exe(base_name: &str) -> PathBuf {
    let exe_name = if cfg!(windows) {
        format!("{base_name}.exe")
    } else {
        base_name.to_string()
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join(&exe_name)))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(exe_name))
}

pub(crate) fn default_spawn_desktop_ui() -> Result<(), String> {
    let binary = resolve_sibling_exe("diff-desktop");
    Command::new(&binary)
        .spawn()
        .map_err(|e| format!("Failed to launch {} ({e})", binary.display()))?;
    info!(path = %binary.display(), "Spawned diff-desktop UI from diff-service");
    Ok(())
}
