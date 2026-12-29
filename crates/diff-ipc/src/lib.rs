pub mod ui;

#[cfg(windows)]
pub use ui::ui_pipe;
pub use ui::{
    DEFAULT_UI_PIPE_NAME, MAX_UI_FRAME_BYTES, SavedNavState, UI_PROTOCOL_VERSION, UiEvent,
    UiRequest, UiResponse, UiWireMessage, read_ui_frame, write_ui_frame,
};

use diff_types::OverlayCommand;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\diff-ipc-v1";
pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024; // 4 MiB

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Codec(#[from] serde_json::Error),
    #[error("frame length {0} exceeds maximum allowed bytes")]
    FrameTooLarge(usize),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
pub enum IpcMessage {
    Ping { seq: u64 },
    Pong { seq: u64 },
    Command(OverlayCommand),
}

/// Write a length-prefixed JSON frame (4-byte big-endian length header + UTF-8 JSON payload).
pub async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &IpcMessage,
) -> Result<(), IpcError> {
    let payload = serde_json::to_vec(message)?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(IpcError::FrameTooLarge(payload.len()));
    }
    let len = payload.len() as u32;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

/// Read a length-prefixed JSON frame. Returns `Ok(None)` on clean EOF.
pub async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<IpcMessage>, IpcError> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(IpcError::Io(err)),
    }

    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(IpcError::FrameTooLarge(len));
    }

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    let message = serde_json::from_slice(&payload)?;
    Ok(Some(message))
}

#[cfg(windows)]
pub mod pipe {
    use diff_types::OverlayCommand;
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };
    use tokio::sync::broadcast;
    use tracing::{debug, info, warn};

    use super::{DEFAULT_PIPE_NAME, IpcError, IpcMessage, write_frame};

    pub fn create_server(
        pipe_name: Option<&str>,
        first_instance: bool,
    ) -> Result<NamedPipeServer, IpcError> {
        let name = pipe_name.unwrap_or(DEFAULT_PIPE_NAME);
        let server = ServerOptions::new()
            .first_pipe_instance(first_instance)
            .create(name)?;
        Ok(server)
    }

    pub fn connect_client(pipe_name: Option<&str>) -> Result<NamedPipeClient, IpcError> {
        let name = pipe_name.unwrap_or(DEFAULT_PIPE_NAME);
        let client = ClientOptions::new().open(name)?;
        Ok(client)
    }

    /// Runs a multi-client Windows Named Pipe IPC server that pushes every `OverlayCommand`
    /// broadcast on `cmd_tx` to connected `diff-overlay` processes, plus an initial payload on connect.
    pub async fn run_overlay_ipc_server(
        cmd_tx: broadcast::Sender<OverlayCommand>,
        initial_command: std::sync::Arc<tokio::sync::RwLock<Option<OverlayCommand>>>,
    ) {
        let (_tx, rx) = tokio::sync::watch::channel(false);
        run_overlay_ipc_server_with_shutdown(cmd_tx, initial_command, rx).await;
    }

    /// Runs the overlay Named Pipe IPC server until `shutdown_rx` signals `true`.
    pub async fn run_overlay_ipc_server_with_shutdown(
        cmd_tx: broadcast::Sender<OverlayCommand>,
        initial_command: std::sync::Arc<tokio::sync::RwLock<Option<OverlayCommand>>>,
        shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) {
        run_overlay_ipc_server_on_pipe_with_shutdown(None, cmd_tx, initial_command, shutdown_rx)
            .await;
    }

    /// Runs the overlay Named Pipe IPC server on an optional custom pipe name until `shutdown_rx` signals `true`.
    pub async fn run_overlay_ipc_server_on_pipe_with_shutdown(
        pipe_name: Option<String>,
        cmd_tx: broadcast::Sender<OverlayCommand>,
        initial_command: std::sync::Arc<tokio::sync::RwLock<Option<OverlayCommand>>>,
        mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) {
        let mut first = true;
        loop {
            if *shutdown_rx.borrow() {
                break;
            }
            let server = match create_server(pipe_name.as_deref(), first) {
                Ok(s) => {
                    first = false;
                    s
                }
                Err(err) => {
                    warn!(error = %err, "Failed to create diff-ipc named pipe server");
                    tokio::select! {
                        _ = shutdown_rx.changed() => {
                            if *shutdown_rx.borrow() {
                                break;
                            }
                        }
                        _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => {}
                    }
                    continue;
                }
            };

            let connected = tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                    continue;
                }
                res = server.connect() => res,
            };

            if let Err(err) = connected {
                warn!(error = %err, "Named pipe client connect error");
                continue;
            }

            info!("diff-overlay connected over Named Pipe IPC");
            let mut rx = cmd_tx.subscribe();
            let init = initial_command.read().await.clone();
            let mut conn_shutdown = shutdown_rx.clone();

            tokio::spawn(async move {
                let mut conn = server;
                if let Some(cmd) = init
                    && let Err(err) = write_frame(&mut conn, &IpcMessage::Command(cmd)).await
                {
                    debug!(error = %err, "Failed to send initial overlay payload");
                    return;
                }

                loop {
                    tokio::select! {
                        _ = conn_shutdown.changed() => {
                            if *conn_shutdown.borrow() {
                                break;
                            }
                        }
                        recv = rx.recv() => {
                            match recv {
                                Ok(cmd) => {
                                    if let Err(err) =
                                        write_frame(&mut conn, &IpcMessage::Command(cmd)).await
                                    {
                                        debug!(error = %err, "diff-overlay disconnected");
                                        break;
                                    }
                                }
                                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                                Err(broadcast::error::RecvError::Closed) => break,
                            }
                        }
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::{AppPhase, StateSnapshot};

    #[tokio::test]
    async fn roundtrip_frame_serialization() {
        let (mut tx, mut rx) = tokio::io::duplex(4096);
        let msg = IpcMessage::Command(OverlayCommand::SyncState(Box::new(StateSnapshot {
            patch: "15.24.1".into(),
            phase: AppPhase::ChampSelect,
            mock_mode: true,
            draft: None,
            live_game: None,
        })));

        write_frame(&mut tx, &msg).await.expect("write frame");
        let decoded = read_frame(&mut rx)
            .await
            .expect("read frame")
            .expect("expected message");

        match decoded {
            IpcMessage::Command(OverlayCommand::SyncState(snap)) => {
                assert_eq!(snap.patch, "15.24.1");
                assert_eq!(snap.phase, AppPhase::ChampSelect);
            }
            other => panic!("unexpected decoded message: {other:?}"),
        }
    }

    #[tokio::test]
    async fn rejects_oversized_overlay_frame_before_allocation() {
        let (mut tx, mut rx) = tokio::io::duplex(64);
        let too_large = (MAX_FRAME_BYTES as u32) + 1;
        tx.write_all(&too_large.to_be_bytes()).await.unwrap();
        tx.flush().await.unwrap();

        let err = read_frame(&mut rx)
            .await
            .expect_err("expected FrameTooLarge");
        assert!(matches!(err, IpcError::FrameTooLarge(n) if n == MAX_FRAME_BYTES + 1));
    }
}
