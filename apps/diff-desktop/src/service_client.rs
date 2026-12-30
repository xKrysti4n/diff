//! Stage 3 IPC client backend connecting `diff-desktop` to the independent `diff-service`
//! background process over Windows Named Pipes (`\\.\pipe\diff-ui-ipc-v1`).
//!
//! Features:
//! - Automatic background spawning of `diff-service.exe` (`CREATE_NO_WINDOW`) when not running.
//! - Versioned `Hello` / `Welcome` handshake with initial state hydration.
//! - Transparent reconnect on pipe disconnect (resyncs snapshot, config, LCU & overlay status).
//! - Clean separation of UI window close from `diff-service` and `diff-overlay` lifecycle
//!   (`shutdown_overlay_sync` is a no-op because `diff-service` owns the overlay).

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use diff_ipc::{
    DEFAULT_UI_PIPE_NAME, SavedNavState, UI_PROTOCOL_VERSION, UiEvent, UiRequest, UiResponse,
    UiWireMessage, read_ui_frame, write_ui_frame,
};
use diff_types::{
    AppEvent, AugmentRecommendation, CacheStatus, ChampionBuild, ChampionId, DraftState,
    FeedbackSubmission, FixtureSummary, GameMode, ItemId, LcuStatus, MockScenario, Role,
    RunePageSetup, StateSnapshot, StaticCatalog, SummonerSpellId, TierListEntry, TierListFilter,
    UserConfig,
};
use tokio::sync::{Mutex, Notify, RwLock, broadcast, mpsc, oneshot, watch};
use tracing::{debug, info, warn};

use crate::data::{DesktopBackend, ServiceConnectionState, TierListDataService, UpdateStatus};

type PendingMap = Arc<Mutex<HashMap<u64, oneshot::Sender<Result<UiResponse, String>>>>>;

struct OutboundRequest {
    id: u64,
    request: UiRequest,
    reply: oneshot::Sender<Result<UiResponse, String>>,
}

/// `DesktopBackend` implementation talking to `diff-service` over Named Pipe IPC.
pub struct RemoteServiceBackend {
    pipe_name: String,
    req_tx: mpsc::UnboundedSender<OutboundRequest>,
    next_id: AtomicU64,
    app_events_tx: broadcast::Sender<AppEvent>,
    ui_events_tx: broadcast::Sender<UiEvent>,
    overlay_running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    conn_state_tx: watch::Sender<ServiceConnectionState>,
    _conn_state_rx: watch::Receiver<ServiceConnectionState>,
    reconnect_notify: Arc<Notify>,
    initial_saved_nav: Arc<RwLock<Option<SavedNavState>>>,
}

impl RemoteServiceBackend {
    /// Connects to an already-running `diff-service` or spawns `diff-service.exe` next to
    /// `diff-desktop.exe` and retries until connected (up to ~3 seconds).
    ///
    /// Returns an explicit error if the service is missing, incompatible, or unreachable.
    #[cfg(windows)]
    pub fn connect_or_spawn(
        pipe_name: Option<String>,
        rt: &tokio::runtime::Handle,
    ) -> Result<Arc<Self>, String> {
        let _enter = rt.enter();
        let pipe = pipe_name.unwrap_or_else(|| DEFAULT_UI_PIPE_NAME.to_string());
        let client = try_connect_or_spawn_pipe(&pipe)?;
        Self::start_with_initial_result(pipe, Ok(client), rt, true)
    }

    /// Production constructor that ALWAYS returns a `RemoteServiceBackend` without silently
    /// falling back to `LocalCoreDataService`. If `diff-service` is missing, incompatible, or
    /// unreachable, the backend enters `ServiceConnectionState::Unavailable` so the desktop UI
    /// can present a recoverable error and retry via `reconnect_service()`.
    #[cfg(windows)]
    pub fn connect_with_recovery(
        pipe_name: Option<String>,
        rt: &tokio::runtime::Handle,
    ) -> Arc<Self> {
        let _enter = rt.enter();
        let pipe = pipe_name.unwrap_or_else(|| DEFAULT_UI_PIPE_NAME.to_string());
        let initial = try_connect_or_spawn_pipe(&pipe);
        match Self::start_with_initial_result(pipe.clone(), initial, rt, false) {
            Ok(backend) => backend,
            Err(err) => {
                // Defensive fallback: should not happen when strict=false, but never panic.
                warn!(error = %err, "Failed to initialize recoverable service client");
                let (req_tx, _req_rx) = mpsc::unbounded_channel();
                let (app_events_tx, _) = broadcast::channel(128);
                let (ui_events_tx, _) = broadcast::channel(128);
                let (conn_state_tx, conn_state_rx) =
                    watch::channel(ServiceConnectionState::Unavailable { message: err });
                Arc::new(Self {
                    pipe_name: pipe,
                    req_tx,
                    next_id: AtomicU64::new(1),
                    app_events_tx,
                    ui_events_tx,
                    overlay_running: Arc::new(AtomicBool::new(false)),
                    connected: Arc::new(AtomicBool::new(false)),
                    conn_state_tx,
                    _conn_state_rx: conn_state_rx,
                    reconnect_notify: Arc::new(Notify::new()),
                    initial_saved_nav: Arc::new(RwLock::new(None)),
                })
            }
        }
    }

    /// Sends a one-shot `OpenUiWindow` request to an already-running `diff-service` so the
    /// existing `diff-desktop` window is focused instead of launching a duplicate window.
    #[cfg(windows)]
    pub fn request_focus_existing_window(
        pipe_name: Option<&str>,
        rt: &tokio::runtime::Handle,
    ) -> bool {
        let pipe = pipe_name
            .map(str::to_string)
            .unwrap_or_else(|| DEFAULT_UI_PIPE_NAME.to_string());
        rt.block_on(async move {
            let Ok(client) = diff_ipc::ui_pipe::connect_ui_client(Some(&pipe)) else {
                return false;
            };
            let (mut reader, mut writer) = tokio::io::split(client);
            let hello = UiWireMessage::Hello {
                protocol_version: UI_PROTOCOL_VERSION,
                client_pid: std::process::id(),
            };
            if write_ui_frame(&mut writer, &hello).await.is_err() {
                return false;
            }
            match tokio::time::timeout(Duration::from_secs(2), read_ui_frame(&mut reader)).await {
                Ok(Ok(Some(UiWireMessage::Welcome { .. }))) => {}
                _ => return false,
            }
            let req = UiWireMessage::Request {
                id: 1,
                request: UiRequest::OpenUiWindow,
            };
            if write_ui_frame(&mut writer, &req).await.is_err() {
                return false;
            }
            matches!(
                tokio::time::timeout(Duration::from_secs(2), read_ui_frame(&mut reader)).await,
                Ok(Ok(Some(UiWireMessage::Response {
                    id: 1,
                    result: Ok(UiResponse::Ack),
                })))
            )
        })
    }

    #[cfg(not(windows))]
    pub fn request_focus_existing_window(
        _pipe_name: Option<&str>,
        _rt: &tokio::runtime::Handle,
    ) -> bool {
        false
    }

    #[cfg(windows)]
    fn start_with_initial_result(
        pipe: String,
        initial: Result<tokio::net::windows::named_pipe::NamedPipeClient, String>,
        rt: &tokio::runtime::Handle,
        strict: bool,
    ) -> Result<Arc<Self>, String> {
        let _enter = rt.enter();
        let (req_tx, req_rx) = mpsc::unbounded_channel::<OutboundRequest>();
        let (app_events_tx, _) = broadcast::channel::<AppEvent>(128);
        let (ui_events_tx, _) = broadcast::channel::<UiEvent>(128);
        let overlay_running = Arc::new(AtomicBool::new(false));
        let connected = Arc::new(AtomicBool::new(false));
        let initial_state = match &initial {
            Ok(_) => ServiceConnectionState::Reconnecting {
                message: "Connecting to diff-service…".into(),
            },
            Err(err) => ServiceConnectionState::Unavailable {
                message: err.clone(),
            },
        };
        let (conn_state_tx, conn_state_rx) = watch::channel(initial_state);
        let reconnect_notify = Arc::new(Notify::new());
        let initial_saved_nav = Arc::new(RwLock::new(None));

        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
        let has_initial_client = initial.is_ok();
        let initial_err = initial.as_ref().err().cloned();
        let first_client = initial.ok();

        let bg_pipe = pipe.clone();
        let bg_app_tx = app_events_tx.clone();
        let bg_ui_tx = ui_events_tx.clone();
        let bg_overlay = Arc::clone(&overlay_running);
        let bg_connected = Arc::clone(&connected);
        let bg_conn_state = conn_state_tx.clone();
        let bg_reconnect = Arc::clone(&reconnect_notify);
        let bg_saved_nav = Arc::clone(&initial_saved_nav);

        rt.spawn(async move {
            run_connection_loop(
                bg_pipe,
                first_client,
                initial_err,
                req_rx,
                bg_app_tx,
                bg_ui_tx,
                bg_overlay,
                bg_connected,
                bg_conn_state,
                bg_reconnect,
                bg_saved_nav,
                if has_initial_client {
                    Some(ready_tx)
                } else {
                    None
                },
            )
            .await;
        });

        if has_initial_client {
            match ready_rx.recv_timeout(Duration::from_secs(4)) {
                Ok(Ok(())) => {
                    info!(pipe = %pipe, "Connected diff-desktop to diff-service over UI IPC");
                }
                Ok(Err(e)) => {
                    conn_state_tx
                        .send_replace(ServiceConnectionState::Unavailable { message: e.clone() });
                    if strict {
                        return Err(e);
                    }
                    warn!(error = %e, "Initial diff-service handshake failed; entering recoverable error state");
                }
                Err(_) => {
                    let msg = "Timed out waiting for diff-service Welcome handshake".to_string();
                    conn_state_tx.send_replace(ServiceConnectionState::Unavailable {
                        message: msg.clone(),
                    });
                    if strict {
                        return Err(msg);
                    }
                    warn!("{msg}");
                }
            }
        } else if strict {
            let msg = conn_state_tx
                .borrow()
                .message()
                .unwrap_or("Could not connect to diff-service")
                .to_string();
            return Err(msg);
        }

        Ok(Arc::new(Self {
            pipe_name: pipe,
            req_tx,
            next_id: AtomicU64::new(1),
            app_events_tx,
            ui_events_tx,
            overlay_running,
            connected,
            conn_state_tx,
            _conn_state_rx: conn_state_rx,
            reconnect_notify,
            initial_saved_nav,
        }))
    }

    #[cfg(not(windows))]
    pub fn connect_or_spawn(
        _pipe_name: Option<String>,
        _rt: &tokio::runtime::Handle,
    ) -> Result<Arc<Self>, String> {
        Err("Named Pipe UI IPC is only supported on Windows".into())
    }

    #[cfg(not(windows))]
    pub fn connect_with_recovery(
        pipe_name: Option<String>,
        _rt: &tokio::runtime::Handle,
    ) -> Arc<Self> {
        let pipe = pipe_name.unwrap_or_else(|| DEFAULT_UI_PIPE_NAME.to_string());
        let (req_tx, _req_rx) = mpsc::unbounded_channel();
        let (app_events_tx, _) = broadcast::channel(128);
        let (ui_events_tx, _) = broadcast::channel(128);
        let (conn_state_tx, conn_state_rx) = watch::channel(ServiceConnectionState::Unavailable {
            message: "Named Pipe UI IPC is only supported on Windows".into(),
        });
        Arc::new(Self {
            pipe_name: pipe,
            req_tx,
            next_id: AtomicU64::new(1),
            app_events_tx,
            ui_events_tx,
            overlay_running: Arc::new(AtomicBool::new(false)),
            connected: Arc::new(AtomicBool::new(false)),
            conn_state_tx,
            _conn_state_rx: conn_state_rx,
            reconnect_notify: Arc::new(Notify::new()),
            initial_saved_nav: Arc::new(RwLock::new(None)),
        })
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    async fn call(&self, request: UiRequest) -> Result<UiResponse, String> {
        if !self.is_connected() {
            let reason = self
                .conn_state_tx
                .borrow()
                .message()
                .unwrap_or("Not connected to diff-service")
                .to_string();
            return Err(reason);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (reply_tx, reply_rx) = oneshot::channel();
        self.req_tx
            .send(OutboundRequest {
                id,
                request,
                reply: reply_tx,
            })
            .map_err(|_| "diff-service connection manager stopped".to_string())?;

        match tokio::time::timeout(Duration::from_secs(15), reply_rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err("diff-service disconnected while handling request".into()),
            Err(_) => Err("diff-service request timed out".into()),
        }
    }
}

#[cfg(windows)]
fn try_connect_or_spawn_pipe(
    pipe: &str,
) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, String> {
    // Fast check: try connecting directly first
    if let Ok(client) = diff_ipc::ui_pipe::connect_ui_client(Some(pipe)) {
        return Ok(client);
    }

    // Try spawning sibling `diff-service.exe`
    let Some(svc_path) = find_sibling_service_exe() else {
        let expected = expected_sibling_service_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "diff-service.exe".into());
        return Err(format!(
            "diff-service is not running and {} was not found next to diff-desktop.exe. Keep all three binaries together or reinstall diff.",
            expected
        ));
    };

    spawn_service_detached(&svc_path, pipe)?;
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(c) = diff_ipc::ui_pipe::connect_ui_client(Some(pipe)) {
            return Ok(c);
        }
    }

    Err(format!(
        "Started {} but could not connect to diff-service on pipe {pipe}. Check logs or click Retry.",
        svc_path.display()
    ))
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
async fn run_connection_loop(
    pipe_name: String,
    mut first_client: Option<tokio::net::windows::named_pipe::NamedPipeClient>,
    mut blocked_error: Option<String>,
    mut req_rx: mpsc::UnboundedReceiver<OutboundRequest>,
    app_events_tx: broadcast::Sender<AppEvent>,
    ui_events_tx: broadcast::Sender<UiEvent>,
    overlay_running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    conn_state_tx: watch::Sender<ServiceConnectionState>,
    reconnect_notify: Arc<Notify>,
    initial_saved_nav: Arc<RwLock<Option<SavedNavState>>>,
    mut ready_tx: Option<std::sync::mpsc::Sender<Result<(), String>>>,
) {
    let mut ever_connected = false;
    let mut consecutive_failures: u32 = 0;

    loop {
        if let Some(err_msg) = blocked_error.take() {
            conn_state_tx.send_replace(ServiceConnectionState::Unavailable {
                message: err_msg.clone(),
            });
            // Drain incoming requests with the current error until the user triggers a manual retry.
            loop {
                tokio::select! {
                    _ = reconnect_notify.notified() => {
                        conn_state_tx.send_replace(ServiceConnectionState::Reconnecting {
                            message: "Retrying connection to diff-service…".into(),
                        });
                        match try_connect_or_spawn_pipe(&pipe_name) {
                            Ok(client) => {
                                first_client = Some(client);
                                consecutive_failures = 0;
                                break;
                            }
                            Err(err) => {
                                conn_state_tx.send_replace(ServiceConnectionState::Unavailable {
                                    message: err,
                                });
                            }
                        }
                    }
                    maybe_req = req_rx.recv() => {
                        match maybe_req {
                            Some(req) => {
                                let msg = conn_state_tx
                                    .borrow()
                                    .message()
                                    .unwrap_or("diff-service unavailable")
                                    .to_string();
                                let _ = req.reply.send(Err(msg));
                            }
                            None => return,
                        }
                    }
                }
            }
        }

        let client = match first_client.take() {
            Some(c) => c,
            None => match diff_ipc::ui_pipe::connect_ui_client(Some(&pipe_name)) {
                Ok(c) => {
                    consecutive_failures = 0;
                    c
                }
                Err(_) => {
                    consecutive_failures = consecutive_failures.saturating_add(1);
                    // After a brief wait, attempt to respawn sibling diff-service if it exited unexpectedly
                    if consecutive_failures == 3
                        && let Some(svc_path) = find_sibling_service_exe()
                    {
                        let _ = spawn_service_detached(&svc_path, &pipe_name);
                    }
                    if consecutive_failures >= 15 {
                        blocked_error = Some(format!(
                            "Lost connection to diff-service on pipe {pipe_name}. Click Retry to reconnect."
                        ));
                        continue;
                    }
                    tokio::select! {
                        _ = reconnect_notify.notified() => {
                            consecutive_failures = 0;
                            if let Ok(c) = try_connect_or_spawn_pipe(&pipe_name) {
                                first_client = Some(c);
                            }
                        }
                        _ = tokio::time::sleep(Duration::from_millis(400)) => {}
                        maybe_req = req_rx.recv() => {
                            match maybe_req {
                                Some(req) => {
                                    let _ = req.reply.send(Err("Reconnecting to diff-service…".into()));
                                }
                                None => return,
                            }
                        }
                    }
                    continue;
                }
            },
        };

        let (mut reader, mut writer) = tokio::io::split(client);

        // 1. Send versioned Hello
        let hello = UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: std::process::id(),
        };
        if let Err(err) = write_ui_frame(&mut writer, &hello).await {
            warn!(error = %err, "Failed to write Hello to diff-service");
            if let Some(tx) = ready_tx.take() {
                let _ = tx.send(Err(format!("Hello failed: {err}")));
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            continue;
        }

        // 2. Expect Welcome
        match read_ui_frame(&mut reader).await {
            Ok(Some(UiWireMessage::Welcome {
                protocol_version,
                service_pid,
                snapshot,
                config,
                lcu_status,
                overlay_running: ov_run,
                overlay_click_through: ov_ct,
                saved_nav,
            })) => {
                info!(
                    protocol_version,
                    service_pid, "Received Welcome from diff-service"
                );
                overlay_running.store(ov_run, Ordering::Relaxed);
                *initial_saved_nav.write().await = saved_nav;
                connected.store(true, Ordering::Relaxed);
                conn_state_tx.send_replace(ServiceConnectionState::Connected);
                let is_reconnect = ever_connected;
                ever_connected = true;
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.send(Ok(()));
                }
                if is_reconnect {
                    // On reconnect, push resynced state so UI immediately refreshes
                    let _ = ui_events_tx.send(UiEvent::ConfigUpdated(*config));
                    let _ = ui_events_tx.send(UiEvent::OverlayStatus {
                        running: ov_run,
                        click_through: ov_ct,
                    });
                    let _ = app_events_tx.send(AppEvent::ClientConnectionChanged {
                        connected: lcu_status.connected,
                    });
                    let _ = app_events_tx.send(AppEvent::PhaseChanged {
                        phase: snapshot.phase,
                    });
                    if let Some(draft) = snapshot.draft {
                        let _ = app_events_tx.send(AppEvent::DraftUpdated(draft));
                    }
                    if let Some(live) = snapshot.live_game {
                        let _ = app_events_tx.send(AppEvent::LiveGameTick(live));
                    }
                }
            }
            Ok(Some(UiWireMessage::ProtocolMismatch { message, .. })) => {
                warn!(%message, "diff-service protocol mismatch");
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.send(Err(message.clone()));
                }
                // Enter recoverable error state instead of tight-looping on an incompatible service.
                blocked_error = Some(message);
                continue;
            }
            other => {
                debug!(?other, "Unexpected handshake response from diff-service");
                if let Some(tx) = ready_tx.take() {
                    let _ = tx.send(Err("Invalid Welcome frame from diff-service".into()));
                }
                blocked_error =
                    Some("Received an invalid handshake response from diff-service.".into());
                continue;
            }
        }

        // 3. Pump outbound requests & inbound responses/events concurrently
        let pending: PendingMap = Arc::new(Mutex::new(HashMap::new()));
        let (wire_tx, mut wire_rx) = mpsc::unbounded_channel::<UiWireMessage>();

        let writer_task = tokio::spawn(async move {
            while let Some(msg) = wire_rx.recv().await {
                if write_ui_frame(&mut writer, &msg).await.is_err() {
                    break;
                }
            }
        });

        let pending_reader = Arc::clone(&pending);
        let app_tx_reader = app_events_tx.clone();
        let ui_tx_reader = ui_events_tx.clone();
        let ov_reader = Arc::clone(&overlay_running);
        let mut reader_task = tokio::spawn(async move {
            let mut shutting_down = false;
            loop {
                match read_ui_frame(&mut reader).await {
                    Ok(Some(UiWireMessage::Response { id, result })) => {
                        if let Some(tx) = pending_reader.lock().await.remove(&id) {
                            let _ = tx.send(result);
                        }
                    }
                    Ok(Some(UiWireMessage::Event(ev))) => {
                        match &ev {
                            UiEvent::App(app_ev) => {
                                let _ = app_tx_reader.send(app_ev.clone());
                            }
                            UiEvent::OverlayStatus { running, .. } => {
                                ov_reader.store(*running, Ordering::Relaxed);
                            }
                            UiEvent::ServiceShuttingDown => {
                                shutting_down = true;
                            }
                            _ => {}
                        }
                        let _ = ui_tx_reader.send(ev);
                        if shutting_down {
                            break;
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => break,
                }
            }
            shutting_down
        });

        let mut channel_closed = false;
        let mut service_shutdown = false;
        loop {
            tokio::select! {
                res = &mut reader_task => {
                    service_shutdown = res.unwrap_or(false);
                    break;
                }
                maybe_req = req_rx.recv() => {
                    match maybe_req {
                        Some(req) => {
                            pending.lock().await.insert(req.id, req.reply);
                            let msg = UiWireMessage::Request {
                                id: req.id,
                                request: req.request,
                            };
                            if wire_tx.send(msg).is_err() {
                                break;
                            }
                        }
                        None => {
                            channel_closed = true;
                            break;
                        }
                    }
                }
            }
        }

        connected.store(false, Ordering::Relaxed);
        drop(wire_tx);
        reader_task.abort();
        writer_task.abort();

        // Fail any in-flight requests so callers don't hang during reconnect
        let mut leftover = pending.lock().await;
        for (_, tx) in leftover.drain() {
            let _ = tx.send(Err("Lost connection to diff-service; reconnecting…".into()));
        }

        if channel_closed || service_shutdown {
            break;
        }
        warn!("Disconnected from diff-service; attempting automatic reconnect");
        conn_state_tx.send_replace(ServiceConnectionState::Reconnecting {
            message: "Lost connection to diff-service; reconnecting…".into(),
        });
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
}

#[cfg(windows)]
fn expected_sibling_service_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|dir| dir.join("diff-service.exe")))
}

#[cfg(windows)]
fn find_sibling_service_exe() -> Option<PathBuf> {
    expected_sibling_service_path().filter(|p| p.is_file())
}

#[cfg(windows)]
fn spawn_service_detached(path: &PathBuf, pipe_name: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;

    let mut cmd = Command::new(path);
    if pipe_name != DEFAULT_UI_PIPE_NAME {
        cmd.env("DIFF_UI_PIPE", pipe_name);
    }
    cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
        .spawn()
        .map_err(|e| format!("Failed to spawn {} ({e})", path.display()))?;
    info!(path = %path.display(), pipe = %pipe_name, "Auto-spawned diff-service in background");
    Ok(())
}

#[async_trait]
impl TierListDataService for RemoteServiceBackend {
    async fn initialize_catalog(&self, force: bool) -> Result<CacheStatus, String> {
        match self.call(UiRequest::InitializeCatalog { force }).await? {
            UiResponse::CacheStatus(s) => Ok(s),
            other => Err(format!(
                "Unexpected response for InitializeCatalog: {other:?}"
            )),
        }
    }

    async fn get_catalog(&self) -> Result<StaticCatalog, String> {
        match self.call(UiRequest::GetCatalog).await? {
            UiResponse::Catalog(cat) => Ok(*cat),
            other => Err(format!("Unexpected response for GetCatalog: {other:?}")),
        }
    }

    async fn get_tier_list(&self, filter: TierListFilter) -> Result<Vec<TierListEntry>, String> {
        match self.call(UiRequest::GetTierList(filter)).await? {
            UiResponse::TierList(entries) => Ok(entries),
            other => Err(format!("Unexpected response for GetTierList: {other:?}")),
        }
    }
}

#[async_trait]
impl DesktopBackend for RemoteServiceBackend {
    fn is_remote_service(&self) -> bool {
        true
    }

    fn connection_state(&self) -> ServiceConnectionState {
        self.conn_state_tx.borrow().clone()
    }

    fn subscribe_connection_state(&self) -> Option<watch::Receiver<ServiceConnectionState>> {
        Some(self.conn_state_tx.subscribe())
    }

    async fn reconnect_service(&self) -> Result<(), String> {
        if self.is_connected() {
            return Ok(());
        }
        let mut rx = self.conn_state_tx.subscribe();
        self.reconnect_notify.notify_one();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return Err(self
                    .conn_state_tx
                    .borrow()
                    .message()
                    .unwrap_or("Timed out reconnecting to diff-service")
                    .to_string());
            }
            match tokio::time::timeout(remaining, rx.changed()).await {
                Ok(Ok(())) => match rx.borrow().clone() {
                    ServiceConnectionState::Connected => return Ok(()),
                    ServiceConnectionState::Unavailable { message } => return Err(message),
                    ServiceConnectionState::Reconnecting { .. } => continue,
                },
                Ok(Err(_)) => return Err("Connection monitor stopped".into()),
                Err(_) => {
                    return Err(self
                        .conn_state_tx
                        .borrow()
                        .message()
                        .unwrap_or("Timed out reconnecting to diff-service")
                        .to_string());
                }
            }
        }
    }

    async fn shutdown_service(&self) -> Result<(), String> {
        match self.call(UiRequest::ShutdownService).await? {
            UiResponse::Ack => Ok(()),
            other => Err(format!(
                "Unexpected response for ShutdownService: {other:?}"
            )),
        }
    }

    async fn get_cache_status(&self) -> Result<CacheStatus, String> {
        match self.call(UiRequest::GetCacheStatus).await? {
            UiResponse::CacheStatus(s) => Ok(s),
            other => Err(format!("Unexpected response for GetCacheStatus: {other:?}")),
        }
    }

    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<ChampionBuild, String> {
        match self
            .call(UiRequest::GetChampionBuild {
                champion_id,
                mode,
                role,
            })
            .await?
        {
            UiResponse::ChampionBuild(b) => Ok(*b),
            other => Err(format!(
                "Unexpected response for GetChampionBuild: {other:?}"
            )),
        }
    }

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, String> {
        match self
            .call(UiRequest::GetAugmentTierList { champion_id })
            .await?
        {
            UiResponse::AugmentTierList(list) => Ok(list),
            other => Err(format!(
                "Unexpected response for GetAugmentTierList: {other:?}"
            )),
        }
    }

    async fn analyze_draft(
        &self,
        draft: DraftState,
        target_role: Option<Role>,
    ) -> Result<DraftState, String> {
        match self
            .call(UiRequest::AnalyzeDraft { draft, target_role })
            .await?
        {
            UiResponse::Draft(d) => Ok(*d),
            other => Err(format!("Unexpected response for AnalyzeDraft: {other:?}")),
        }
    }

    async fn import_champion_runes(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String> {
        match self
            .call(UiRequest::ImportChampionRunes {
                champion_id,
                mode,
                role,
            })
            .await?
        {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!(
                "Unexpected response for ImportChampionRunes: {other:?}"
            )),
        }
    }

    async fn import_champion_spells(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String> {
        match self
            .call(UiRequest::ImportChampionSpells {
                champion_id,
                mode,
                role,
            })
            .await?
        {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!(
                "Unexpected response for ImportChampionSpells: {other:?}"
            )),
        }
    }

    async fn import_custom_setup(
        &self,
        champion_id: ChampionId,
        runes: RunePageSetup,
        spells: Option<[SummonerSpellId; 2]>,
        mode: Option<GameMode>,
        role: Option<Role>,
        core_items: Option<Vec<ItemId>>,
    ) -> Result<String, String> {
        match self
            .call(UiRequest::ImportCustomSetup {
                champion_id,
                runes,
                spells,
                mode,
                role,
                core_items,
            })
            .await?
        {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!(
                "Unexpected response for ImportCustomSetup: {other:?}"
            )),
        }
    }

    async fn import_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        core_items: Option<Vec<ItemId>>,
    ) -> Result<String, String> {
        match self
            .call(UiRequest::ImportChampionBuild {
                champion_id,
                mode,
                role,
                core_items,
            })
            .await?
        {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!(
                "Unexpected response for ImportChampionBuild: {other:?}"
            )),
        }
    }

    async fn champ_select_action(
        &self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    ) -> Result<String, String> {
        match self
            .call(UiRequest::ChampSelectAction {
                action_id,
                champion_id,
                complete,
            })
            .await?
        {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!(
                "Unexpected response for ChampSelectAction: {other:?}"
            )),
        }
    }

    async fn bench_swap(&self, champion_id: ChampionId) -> Result<String, String> {
        match self.call(UiRequest::BenchSwap { champion_id }).await? {
            UiResponse::Message(m) => Ok(m),
            other => Err(format!("Unexpected response for BenchSwap: {other:?}")),
        }
    }

    async fn get_user_config(&self) -> Result<UserConfig, String> {
        match self.call(UiRequest::GetUserConfig).await? {
            UiResponse::UserConfig(c) => Ok(c),
            other => Err(format!("Unexpected response for GetUserConfig: {other:?}")),
        }
    }

    async fn update_user_config(&self, config: UserConfig) -> Result<UserConfig, String> {
        match self.call(UiRequest::UpdateUserConfig(config)).await? {
            UiResponse::UserConfig(c) => Ok(c),
            other => Err(format!(
                "Unexpected response for UpdateUserConfig: {other:?}"
            )),
        }
    }

    async fn get_state_snapshot(&self) -> Result<StateSnapshot, String> {
        match self.call(UiRequest::GetStateSnapshot).await? {
            UiResponse::StateSnapshot(s) => Ok(*s),
            other => Err(format!(
                "Unexpected response for GetStateSnapshot: {other:?}"
            )),
        }
    }

    async fn get_lcu_status(&self) -> Result<LcuStatus, String> {
        match self.call(UiRequest::GetLcuStatus).await? {
            UiResponse::LcuStatus(l) => Ok(l),
            other => Err(format!("Unexpected response for GetLcuStatus: {other:?}")),
        }
    }

    async fn list_fixtures(&self) -> Result<Vec<FixtureSummary>, String> {
        match self.call(UiRequest::ListFixtures).await? {
            UiResponse::Fixtures(list) => Ok(list),
            other => Err(format!("Unexpected response for ListFixtures: {other:?}")),
        }
    }

    async fn replay_fixture(&self, id: String) -> Result<StateSnapshot, String> {
        match self.call(UiRequest::ReplayFixture { id }).await? {
            UiResponse::StateSnapshot(s) => Ok(*s),
            other => Err(format!("Unexpected response for ReplayFixture: {other:?}")),
        }
    }

    async fn record_fixture(&self, name: Option<String>) -> Result<FixtureSummary, String> {
        match self.call(UiRequest::RecordFixture { name }).await? {
            UiResponse::Fixtures(mut list) => list
                .pop()
                .ok_or_else(|| "Empty fixture response".to_string()),
            other => Err(format!("Unexpected response for RecordFixture: {other:?}")),
        }
    }

    async fn apply_mock_scenario(&self, scenario: MockScenario) -> Result<StateSnapshot, String> {
        match self.call(UiRequest::ApplyMockScenario(scenario)).await? {
            UiResponse::StateSnapshot(s) => Ok(*s),
            other => Err(format!(
                "Unexpected response for ApplyMockScenario: {other:?}"
            )),
        }
    }

    async fn launch_overlay(&self) -> Result<String, String> {
        match self.call(UiRequest::LaunchOverlay).await? {
            UiResponse::Message(m) => {
                self.overlay_running.store(true, Ordering::Relaxed);
                Ok(m)
            }
            other => Err(format!("Unexpected response for LaunchOverlay: {other:?}")),
        }
    }

    async fn stop_overlay(&self) -> Result<String, String> {
        match self.call(UiRequest::StopOverlay).await? {
            UiResponse::Message(m) => {
                self.overlay_running.store(false, Ordering::Relaxed);
                Ok(m)
            }
            other => Err(format!("Unexpected response for StopOverlay: {other:?}")),
        }
    }

    async fn toggle_overlay_click_through(&self) -> Result<bool, String> {
        match self.call(UiRequest::ToggleOverlayClickThrough).await? {
            UiResponse::Bool(v) => Ok(v),
            other => Err(format!(
                "Unexpected response for ToggleOverlayClickThrough: {other:?}"
            )),
        }
    }

    fn is_overlay_running(&self) -> bool {
        self.overlay_running.load(Ordering::Relaxed)
    }

    async fn submit_feedback(&self, submission: FeedbackSubmission) -> Result<(), String> {
        match self.call(UiRequest::SubmitFeedback(submission)).await? {
            UiResponse::Ack => Ok(()),
            other => Err(format!("Unexpected response for SubmitFeedback: {other:?}")),
        }
    }

    async fn check_for_updates(&self) -> UpdateStatus {
        match crate::updater::check_latest_release().await {
            Ok(Some(info)) => UpdateStatus::Available {
                version: info.version,
                notes: info.notes,
                url: info.html_url,
                download_url: info.download_url,
                signature_url: info.signature_url,
                asset_name: info.asset_name,
                is_installer: info.is_installer,
            },
            Ok(None) => UpdateStatus::UpToDate,
            Err(err) => UpdateStatus::Error(err),
        }
    }

    async fn subscribe_events(&self) -> Result<broadcast::Receiver<AppEvent>, String> {
        Ok(self.app_events_tx.subscribe())
    }

    async fn subscribe_ui_events(&self) -> Option<broadcast::Receiver<UiEvent>> {
        Some(self.ui_events_tx.subscribe())
    }

    async fn save_nav_state(&self, nav: SavedNavState) {
        let _ = self.call(UiRequest::SaveNavState(nav)).await;
    }

    async fn get_saved_nav_state(&self) -> Option<SavedNavState> {
        if let Some(cached) = self.initial_saved_nav.read().await.clone() {
            return Some(cached);
        }
        match self.call(UiRequest::GetSavedNavState).await {
            Ok(UiResponse::SavedNavState(nav)) => nav,
            _ => None,
        }
    }

    /// Closing the `diff-desktop` window does NOT stop `diff-overlay` or `diff-service`!
    fn shutdown_overlay_sync(&self) {
        info!("Closing diff-desktop window while leaving diff-service and diff-overlay running");
    }
}
