//! `diff-service`: independent background user process hosting `AppCore`, LCU & Live Client
//! watchers, `diff-overlay` IPC + process management, versioned UI IPC (`diff-ui-ipc-v1`),
//! single-instance locking, and system tray lifecycle.

pub mod instance;
pub mod tray;

use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use diff_core::{
    AppCore, ConfigStore, DDragonAssetStore, LocalJsonMetaProvider, MetaDataProvider,
    RemoteApiProvider,
};
use diff_ipc::{
    SavedNavState, UI_PROTOCOL_VERSION, UiEvent, UiRequest, UiResponse, UiWireMessage,
    read_ui_frame, write_ui_frame,
};
use diff_league::{
    FixtureStore, HybridLeagueClient, LcuHandle, MockLeagueAdapter, run_lcu_watcher,
    run_live_client_poller,
};
use diff_types::{
    AppEvent, AppPhase, AugmentId, FeedbackCategory, FeedbackSubmission, OverlayCommand, UserConfig,
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{Mutex, RwLock, broadcast, watch};
use tracing::{debug, info, warn};

const DEFAULT_FEEDBACK_ENDPOINT: &str = "https://getdiff.pages.dev/get";
const UI_SPAWN_DEBOUNCE: Duration = Duration::from_millis(1200);

pub type UiLauncher = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

struct UiClientGuard {
    state: Arc<ServiceState>,
}

impl Drop for UiClientGuard {
    fn drop(&mut self) {
        self.state
            .connected_ui_clients
            .fetch_sub(1, Ordering::SeqCst);
    }
}

/// Complete in-process state of `diff-service`.
pub struct ServiceState {
    pub core: Arc<AppCore>,
    pub mock: Arc<MockLeagueAdapter>,
    pub hybrid: Arc<HybridLeagueClient>,
    pub lcu: LcuHandle,
    pub fixtures: FixtureStore,
    pub overlay_tx: broadcast::Sender<OverlayCommand>,
    pub latest_overlay_cmd: Arc<RwLock<Option<OverlayCommand>>>,
    pub ui_event_tx: broadcast::Sender<UiEvent>,
    overlay_child: Mutex<Option<Child>>,
    overlay_running: AtomicBool,
    overlay_click_through: AtomicBool,
    saved_nav: RwLock<Option<SavedNavState>>,
    auto_closed_ui_for_game: AtomicBool,
    connected_ui_clients: AtomicUsize,
    bridge_started: AtomicBool,
    watchers_started: AtomicBool,
    shutting_down: AtomicBool,
    last_ui_spawn_at: std::sync::Mutex<Option<Instant>>,
    last_phase: Mutex<AppPhase>,
    ui_launcher: UiLauncher,
    shutdown_tx: watch::Sender<bool>,
}

impl ServiceState {
    /// Production constructor: loads `config.json`, builds `AppCore`, and wires default `diff-desktop` launcher.
    pub fn new(shutdown_tx: watch::Sender<bool>) -> Arc<Self> {
        let initial_cfg = ConfigStore::new().load();
        let local_meta: Arc<dyn MetaDataProvider> = Arc::new(LocalJsonMetaProvider::new());
        let meta_provider: Arc<dyn MetaDataProvider> = match initial_cfg.meta_server_url.as_deref()
        {
            Some(url) if !url.trim().is_empty() => {
                Arc::new(RemoteApiProvider::new(url, local_meta))
            }
            _ => local_meta,
        };
        let asset_store = Arc::new(DDragonAssetStore::new());
        let mock = Arc::new(MockLeagueAdapter::new());
        let lcu = LcuHandle::new();
        let hybrid = Arc::new(HybridLeagueClient::new(
            lcu.clone(),
            mock.clone(),
            initial_cfg.mock_mode,
        ));
        let core = Arc::new(AppCore::new(meta_provider, asset_store, hybrid.clone()));

        Self::from_parts(
            core,
            mock,
            hybrid,
            lcu,
            Arc::new(default_spawn_desktop_ui),
            shutdown_tx,
        )
    }

    /// Lightweight constructor for automated tests with a custom UI launcher hook and mock mode forced on.
    pub fn for_testing(ui_launcher: UiLauncher, shutdown_tx: watch::Sender<bool>) -> Arc<Self> {
        let local_meta: Arc<dyn MetaDataProvider> = Arc::new(LocalJsonMetaProvider::new());
        let asset_store = Arc::new(DDragonAssetStore::new());
        let mock = Arc::new(MockLeagueAdapter::new());
        let lcu = LcuHandle::new();
        let hybrid = Arc::new(HybridLeagueClient::new(lcu.clone(), mock.clone(), true));
        let core = Arc::new(AppCore::new(local_meta, asset_store, hybrid.clone()));

        Self::from_parts(core, mock, hybrid, lcu, ui_launcher, shutdown_tx)
    }

    fn from_parts(
        core: Arc<AppCore>,
        mock: Arc<MockLeagueAdapter>,
        hybrid: Arc<HybridLeagueClient>,
        lcu: LcuHandle,
        ui_launcher: UiLauncher,
        shutdown_tx: watch::Sender<bool>,
    ) -> Arc<Self> {
        let (overlay_tx, _) = broadcast::channel::<OverlayCommand>(64);
        let (ui_event_tx, _) = broadcast::channel::<UiEvent>(128);
        Arc::new(Self {
            core,
            mock,
            hybrid,
            lcu,
            fixtures: FixtureStore::new(),
            overlay_tx,
            latest_overlay_cmd: Arc::new(RwLock::new(None)),
            ui_event_tx,
            overlay_child: Mutex::new(None),
            overlay_running: AtomicBool::new(false),
            overlay_click_through: AtomicBool::new(false),
            saved_nav: RwLock::new(None),
            auto_closed_ui_for_game: AtomicBool::new(false),
            connected_ui_clients: AtomicUsize::new(0),
            bridge_started: AtomicBool::new(false),
            watchers_started: AtomicBool::new(false),
            shutting_down: AtomicBool::new(false),
            last_ui_spawn_at: std::sync::Mutex::new(None),
            last_phase: Mutex::new(AppPhase::Disconnected),
            ui_launcher,
            shutdown_tx,
        })
    }

    pub fn connected_ui_clients(&self) -> usize {
        self.connected_ui_clients.load(Ordering::SeqCst)
    }

    pub fn watchers_started(&self) -> bool {
        self.watchers_started.load(Ordering::SeqCst)
    }

    /// Spawns the `AppEvent` forwarder that feeds:
    /// 1. `diff-overlay` over `overlay_tx` (`OverlayCommand::SyncPayload`),
    /// 2. connected `diff-desktop` clients over `ui_event_tx` (`UiEvent::App`),
    /// 3. optional in-game UI auto-close & post-match UI auto-reopen.
    ///
    /// Idempotent: calling more than once is a no-op so duplicate event bridges cannot run.
    pub fn spawn_event_bridge(self: &Arc<Self>) -> bool {
        if self.bridge_started.swap(true, Ordering::SeqCst) {
            return false;
        }
        let state = Arc::clone(self);
        let mut rx = self.core.bus.subscribe_events();
        let mut shutdown_rx = self.shutdown_tx.subscribe();

        tokio::spawn(async move {
            let mut detected: Vec<AugmentId> = Vec::new();
            let init_payload = state.core.build_overlay_payload(&detected).await;
            *state.latest_overlay_cmd.write().await =
                Some(OverlayCommand::SyncPayload(init_payload));

            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    evt_res = rx.recv() => {
                        let event = match evt_res {
                            Ok(e) => e,
                            Err(broadcast::error::RecvError::Lagged(_)) => continue,
                            Err(broadcast::error::RecvError::Closed) => break,
                        };

                        match &event {
                            AppEvent::AugmentOptionsDetected { options } => {
                                detected = options.clone();
                            }
                            AppEvent::PhaseChanged { phase } => {
                                if *phase == AppPhase::Disconnected {
                                    detected.clear();
                                }
                                state.handle_phase_transition(*phase).await;
                            }
                            AppEvent::LiveGameTick(_) => {
                                state.handle_phase_transition(AppPhase::InGame).await;
                            }
                            _ => {}
                        }

                        // Forward incremental AppEvent to connected UI clients
                        let _ = state.ui_event_tx.send(UiEvent::App(event));

                        // Build & forward self-contained payload to diff-overlay
                        let payload = state.core.build_overlay_payload(&detected).await;
                        let cmd = OverlayCommand::SyncPayload(payload);
                        *state.latest_overlay_cmd.write().await = Some(cmd.clone());
                        let _ = state.overlay_tx.send(cmd);
                    }
                }
            }
        });
        true
    }

    /// Spawns LCU lockfile watcher, Live Client poller, and the `diff-overlay` Named Pipe server.
    ///
    /// Idempotent: calling more than once is a no-op so duplicate background watchers cannot run.
    pub fn spawn_background_watchers(self: &Arc<Self>) -> bool {
        if self.watchers_started.swap(true, Ordering::SeqCst) {
            return false;
        }

        let core_lcu = Arc::clone(&self.core);
        let lcu_handle = self.lcu.clone();
        let mut lcu_shutdown = self.shutdown_tx.subscribe();
        tokio::spawn(async move {
            tokio::select! {
                _ = async {
                    while !*lcu_shutdown.borrow() {
                        if lcu_shutdown.changed().await.is_err() {
                            break;
                        }
                    }
                } => {}
                _ = run_lcu_watcher(core_lcu, lcu_handle) => {}
            }
        });

        let core_live = Arc::clone(&self.core);
        let mut live_shutdown = self.shutdown_tx.subscribe();
        tokio::spawn(async move {
            tokio::select! {
                _ = async {
                    while !*live_shutdown.borrow() {
                        if live_shutdown.changed().await.is_err() {
                            break;
                        }
                    }
                } => {}
                _ = run_live_client_poller(core_live) => {}
            }
        });

        #[cfg(windows)]
        {
            let tx = self.overlay_tx.clone();
            let latest = Arc::clone(&self.latest_overlay_cmd);
            let ov_shutdown = self.shutdown_tx.subscribe();
            tokio::spawn(async move {
                diff_ipc::pipe::run_overlay_ipc_server_with_shutdown(tx, latest, ov_shutdown).await;
            });
        }
        true
    }

    async fn handle_phase_transition(&self, next_phase: AppPhase) {
        let mut prev_guard = self.last_phase.lock().await;
        let prev = *prev_guard;
        *prev_guard = next_phase;
        drop(prev_guard);

        if prev == next_phase {
            return;
        }

        if next_phase == AppPhase::InGame {
            let cfg = self.core.get_config().await;
            let has_ui_listener = self.connected_ui_clients.load(Ordering::SeqCst) > 0
                || self.ui_event_tx.receiver_count() > 0;
            if cfg.close_ui_in_game && has_ui_listener {
                info!("Match entered InGame with close_ui_in_game=true; requesting UI close");
                self.auto_closed_ui_for_game.store(true, Ordering::SeqCst);
                let _ = self.ui_event_tx.send(UiEvent::CloseUiForGame);
            }
        } else if prev == AppPhase::InGame
            && self.auto_closed_ui_for_game.swap(false, Ordering::SeqCst)
        {
            if self.connected_ui_clients.load(Ordering::SeqCst) > 0 {
                info!(
                    ?next_phase,
                    "Match ended with desktop UI already connected; focusing existing window instead of duplicating"
                );
                let _ = self.ui_event_tx.send(UiEvent::FocusWindow);
                return;
            }
            info!(?next_phase, "Match ended; reopening diff-desktop UI");
            if let Err(err) = self.spawn_ui_debounced() {
                warn!(error = %err, "Failed to auto-reopen diff-desktop after match");
            }
        }
    }

    fn spawn_ui_debounced(&self) -> Result<(), String> {
        let now = Instant::now();
        {
            let mut last = self
                .last_ui_spawn_at
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(prev) = *last {
                if now.duration_since(prev) < UI_SPAWN_DEBOUNCE {
                    debug!("Suppressing duplicate diff-desktop spawn within debounce window");
                    return Ok(());
                }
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
        if let Some(child) = guard.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                self.overlay_running.store(true, Ordering::Relaxed);
                return Ok("Overlay is already running".into());
            }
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

    pub async fn build_welcome(&self) -> UiWireMessage {
        UiWireMessage::Welcome {
            protocol_version: UI_PROTOCOL_VERSION,
            service_pid: std::process::id(),
            snapshot: self.core.snapshot(),
            config: self.core.get_config().await,
            lcu_status: self.lcu.status().await,
            overlay_running: self.is_overlay_running(),
            overlay_click_through: self.is_overlay_click_through(),
            saved_nav: self.saved_nav.read().await.clone(),
        }
    }

    pub async fn handle_request(&self, req: UiRequest) -> Result<UiResponse, String> {
        match req {
            UiRequest::InitializeCatalog { force } => self
                .core
                .initialize_catalog(force)
                .await
                .map(UiResponse::CacheStatus)
                .map_err(|e| e.to_string()),
            UiRequest::GetCatalog => {
                Ok(UiResponse::Catalog(Box::new(self.core.get_catalog().await)))
            }
            UiRequest::GetCacheStatus => {
                Ok(UiResponse::CacheStatus(self.core.get_cache_status().await))
            }
            UiRequest::GetTierList(filter) => self
                .core
                .get_tier_list(&filter)
                .await
                .map(UiResponse::TierList)
                .map_err(|e| e.to_string()),
            UiRequest::GetChampionBuild {
                champion_id,
                mode,
                role,
            } => self
                .core
                .get_champion_build(champion_id, mode, role)
                .await
                .map(|b| UiResponse::ChampionBuild(Box::new(b)))
                .map_err(|e| e.to_string()),
            UiRequest::GetAugmentTierList { champion_id } => self
                .core
                .get_augment_tier_list(champion_id)
                .await
                .map(UiResponse::AugmentTierList)
                .map_err(|e| e.to_string()),
            UiRequest::AnalyzeDraft { draft, target_role } => Ok(UiResponse::Draft(Box::new(
                self.core.analyze_draft(&draft, target_role).await,
            ))),
            UiRequest::ImportChampionRunes {
                champion_id,
                mode,
                role,
            } => self
                .core
                .import_champion_runes(champion_id, mode, role)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::ImportChampionSpells {
                champion_id,
                mode,
                role,
            } => self
                .core
                .import_champion_spells(champion_id, mode, role)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::ImportCustomSetup {
                champion_id,
                runes,
                spells,
            } => self
                .core
                .import_custom_setup(champion_id, runes, spells)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::GetUserConfig => Ok(UiResponse::UserConfig(self.core.get_config().await)),
            UiRequest::UpdateUserConfig(cfg) => {
                self.hybrid.set_mock_mode(cfg.mock_mode);
                let saved: UserConfig = self
                    .core
                    .update_config(cfg)
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = self.ui_event_tx.send(UiEvent::ConfigUpdated(saved.clone()));
                Ok(UiResponse::UserConfig(saved))
            }
            UiRequest::GetStateSnapshot => {
                Ok(UiResponse::StateSnapshot(Box::new(self.core.snapshot())))
            }
            UiRequest::GetLcuStatus => Ok(UiResponse::LcuStatus(self.lcu.status().await)),
            UiRequest::ListFixtures => Ok(UiResponse::Fixtures(self.fixtures.list())),
            UiRequest::ReplayFixture { id } => self
                .fixtures
                .replay(&id, &self.core.bus)
                .map(|s| UiResponse::StateSnapshot(Box::new(s)))
                .map_err(|e| e.to_string()),
            UiRequest::RecordFixture { name } => {
                let client = self.lcu.client().await.ok_or_else(|| {
                    "League Client is not running (lockfile not found)".to_string()
                })?;
                let saved = self
                    .fixtures
                    .record_from_lcu(&client, name.as_deref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(UiResponse::Fixtures(vec![saved]))
            }
            UiRequest::ApplyMockScenario(scenario) => {
                let snap = self.mock.apply_scenario(scenario, &self.core.bus);
                Ok(UiResponse::StateSnapshot(Box::new(snap)))
            }
            UiRequest::LaunchOverlay => self.launch_overlay().await.map(UiResponse::Message),
            UiRequest::StopOverlay => self.stop_overlay().await.map(UiResponse::Message),
            UiRequest::ToggleOverlayClickThrough => self
                .toggle_overlay_click_through()
                .await
                .map(UiResponse::Bool),
            UiRequest::SubmitFeedback(sub) => {
                self.submit_feedback(sub).await?;
                Ok(UiResponse::Ack)
            }
            UiRequest::SaveNavState(nav) => {
                *self.saved_nav.write().await = Some(nav);
                Ok(UiResponse::Ack)
            }
            UiRequest::GetSavedNavState => Ok(UiResponse::SavedNavState(
                self.saved_nav.read().await.clone(),
            )),
            UiRequest::OpenUiWindow => {
                self.open_ui_window()?;
                Ok(UiResponse::Ack)
            }
            UiRequest::ShutdownService => {
                self.request_shutdown().await;
                Ok(UiResponse::Ack)
            }
        }
    }

    async fn submit_feedback(&self, submission: FeedbackSubmission) -> Result<(), String> {
        let message = submission.message.trim();
        if message.is_empty() {
            return Err("Feedback message cannot be empty.".into());
        }
        let (category_key, label, color) = match submission.category {
            FeedbackCategory::Bug => ("bug", "Bug Report", 0xe57373u32),
            FeedbackCategory::Feature => ("feature", "Feature Request", 0x4ade80u32),
            FeedbackCategory::Ui => ("ui", "UI / UX", 0x60a5fau32),
            FeedbackCategory::Data => ("data", "Data / Builds", 0xe6b968u32),
            FeedbackCategory::Other => ("other", "Feedback", 0xa1a1aau32),
        };
        let cfg = self.core.get_config().await;
        let snap = self.core.snapshot();
        let author_name = submission
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Anonymous");
        let description = if message.len() > 1900 {
            format!("{}…", &message[..1900])
        } else {
            message.to_string()
        };
        let diagnostics = if submission.include_diagnostics {
            format!(
                "v{} (GPUI/service) · Patch {} · Phase {:?} · OS {}",
                env!("CARGO_PKG_VERSION"),
                snap.patch,
                snap.phase,
                std::env::consts::OS
            )
        } else {
            String::new()
        };

        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;

        if let Some(webhook_url) = cfg
            .feedback_webhook_url
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
        {
            let mut fields = vec![
                serde_json::json!({ "name": "Category", "value": label, "inline": true }),
                serde_json::json!({ "name": "From", "value": author_name, "inline": true }),
            ];
            if !diagnostics.is_empty() {
                fields.push(serde_json::json!({
                    "name": "Diagnostics",
                    "value": format!("`{diagnostics}`"),
                    "inline": false
                }));
            }
            let payload = serde_json::json!({
                "username": "diff feedback",
                "embeds": [{
                    "title": format!("[{label}] User Feedback"),
                    "description": description,
                    "color": color,
                    "fields": fields,
                }]
            });
            let resp = client
                .post(webhook_url)
                .json(&payload)
                .send()
                .await
                .map_err(|_| "Failed to reach Discord. Check your connection.".to_string())?;
            if !resp.status().is_success() {
                return Err(format!(
                    "Discord rejected feedback (HTTP {}).",
                    resp.status().as_u16()
                ));
            }
            return Ok(());
        }

        let endpoint = option_env!("DIFF_FEEDBACK_ENDPOINT")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_FEEDBACK_ENDPOINT);
        let payload = serde_json::json!({
            "category": category_key,
            "message": description,
            "author": author_name,
            "diagnostics": diagnostics,
        });
        let resp = client
            .post(endpoint)
            .json(&payload)
            .send()
            .await
            .map_err(|_| "Failed to reach the feedback service.".to_string())?;
        if !resp.status().is_success() {
            return Err(format!(
                "Feedback service returned HTTP {}.",
                resp.status().as_u16()
            ));
        }
        Ok(())
    }
}

/// Serve a single bidirectional UI IPC stream (`Hello`/`Welcome` handshake + concurrent
/// request/response + incremental `UiEvent` push). Transport-agnostic for easy testing.
pub async fn serve_ui_connection<S>(stream: S, state: Arc<ServiceState>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut reader, mut writer) = tokio::io::split(stream);

    // 1. Versioned handshake
    let first = match read_ui_frame(&mut reader).await {
        Ok(Some(msg)) => msg,
        Ok(None) => return,
        Err(err) => {
            debug!(error = %err, "UI client closed before handshake");
            return;
        }
    };

    match first {
        UiWireMessage::Hello {
            protocol_version,
            client_pid,
        } => {
            if protocol_version != UI_PROTOCOL_VERSION {
                let _ = write_ui_frame(
                    &mut writer,
                    &UiWireMessage::ProtocolMismatch {
                        server_version: UI_PROTOCOL_VERSION,
                        client_version: protocol_version,
                        message: format!(
                            "Protocol mismatch: service supports v{UI_PROTOCOL_VERSION}, client sent v{protocol_version}"
                        ),
                    },
                )
                .await;
                return;
            }
            info!(
                client_pid,
                protocol_version, "diff-desktop connected over UI IPC"
            );
        }
        _ => {
            let _ = write_ui_frame(
                &mut writer,
                &UiWireMessage::ProtocolMismatch {
                    server_version: UI_PROTOCOL_VERSION,
                    client_version: 0,
                    message: "Expected Hello handshake frame".into(),
                },
            )
            .await;
            return;
        }
    }

    // Track active UI connection and cancel any pending post-match auto-reopen
    // (covers manual relaunch from desktop shortcut/Start Menu during InGame).
    state.connected_ui_clients.fetch_add(1, Ordering::SeqCst);
    state.auto_closed_ui_for_game.store(false, Ordering::SeqCst);
    if let Ok(mut last) = state.last_ui_spawn_at.lock() {
        *last = None;
    }
    let _client_guard = UiClientGuard {
        state: Arc::clone(&state),
    };

    // 2. Subscribe BEFORE sending Welcome so no incremental delta is missed
    let mut ev_rx = state.ui_event_tx.subscribe();
    let welcome = state.build_welcome().await;
    if write_ui_frame(&mut writer, &welcome).await.is_err() {
        return;
    }

    let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<UiWireMessage>(128);

    // Writer task
    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if write_ui_frame(&mut writer, &msg).await.is_err() {
                break;
            }
        }
    });

    // Event forwarder task
    let ev_out = out_tx.clone();
    let event_task = tokio::spawn(async move {
        loop {
            match ev_rx.recv().await {
                Ok(ev) => {
                    let is_shutdown = matches!(ev, UiEvent::ServiceShuttingDown);
                    if ev_out.send(UiWireMessage::Event(ev)).await.is_err() {
                        break;
                    }
                    if is_shutdown {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // Reader / dispatcher loop
    loop {
        match read_ui_frame(&mut reader).await {
            Ok(Some(UiWireMessage::Request { id, request })) => {
                let st = Arc::clone(&state);
                let reply_tx = out_tx.clone();
                tokio::spawn(async move {
                    let result = st.handle_request(request).await;
                    let _ = reply_tx.send(UiWireMessage::Response { id, result }).await;
                });
            }
            Ok(Some(UiWireMessage::Ping { seq })) => {
                if out_tx.send(UiWireMessage::Pong { seq }).await.is_err() {
                    break;
                }
            }
            Ok(Some(_)) => {}
            Ok(None) | Err(_) => break,
        }
    }

    drop(out_tx);
    event_task.abort();
    let _ = writer_task.await;
    debug!("diff-desktop disconnected from UI IPC");
}

/// Multi-client Windows Named Pipe server for the versioned UI IPC channel.
#[cfg(windows)]
pub async fn run_ui_ipc_server(
    pipe_name: Option<String>,
    state: Arc<ServiceState>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let mut first = true;
    loop {
        if *shutdown_rx.borrow() {
            break;
        }
        let server = match diff_ipc::ui_pipe::create_ui_server(pipe_name.as_deref(), first) {
            Ok(s) => {
                first = false;
                s
            }
            Err(err) => {
                warn!(error = %err, "Failed to create UI IPC named pipe server");
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                continue;
            }
        };

        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    break;
                }
            }
            res = server.connect() => {
                match res {
                    Ok(()) => {
                        let st = Arc::clone(&state);
                        tokio::spawn(async move {
                            serve_ui_connection(server, st).await;
                        });
                    }
                    Err(err) => {
                        warn!(error = %err, "UI IPC client connect error");
                    }
                }
            }
        }
    }
    info!("UI IPC server stopped");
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

fn default_spawn_desktop_ui() -> Result<(), String> {
    let binary = resolve_sibling_exe("diff-desktop");
    Command::new(&binary)
        .spawn()
        .map_err(|e| format!("Failed to launch {} ({e})", binary.display()))?;
    info!(path = %binary.display(), "Spawned diff-desktop UI from diff-service");
    Ok(())
}
