use std::thread;
use std::time::Duration;

use diff_ipc::{IpcMessage, read_frame};
use egui_winit::winit::event_loop::EventLoopProxy;
use tracing::{debug, info};

use crate::state::OverlayEvent;

/// Spawns a background Tokio runtime thread that connects to `diff-app` over the
/// Windows Named Pipe (`\\.\pipe\diff-ipc-v1`) and forwards `OverlayCommand`s to `winit`.
pub fn spawn_ipc_listener(proxy: EventLoopProxy<OverlayEvent>) {
    thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("failed to build overlay IPC tokio runtime");

        rt.block_on(async move {
            #[cfg(windows)]
            let pipe_name = std::env::var("DIFF_OVERLAY_PIPE")
                .ok()
                .filter(|s| !s.trim().is_empty());
            #[cfg(windows)]
            loop {
                match diff_ipc::pipe::connect_client(pipe_name.as_deref()) {
                    Ok(mut pipe) => {
                        info!("Connected to diff-core over Named Pipe IPC");
                        let _ = proxy.send_event(OverlayEvent::IpcConnectionChanged(true));

                        loop {
                            match read_frame(&mut pipe).await {
                                Ok(Some(IpcMessage::Command(cmd))) => {
                                    if proxy.send_event(OverlayEvent::Command(cmd)).is_err() {
                                        return;
                                    }
                                }
                                Ok(Some(IpcMessage::Ping { .. } | IpcMessage::Pong { .. })) => {}
                                Ok(None) => {
                                    debug!("IPC pipe closed by host");
                                    break;
                                }
                                Err(err) => {
                                    debug!(error = %err, "IPC read error");
                                    break;
                                }
                            }
                        }

                        let _ = proxy.send_event(OverlayEvent::IpcConnectionChanged(false));
                    }
                    Err(_) => {
                        // Host not running yet; retry quietly
                    }
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
    });
}
