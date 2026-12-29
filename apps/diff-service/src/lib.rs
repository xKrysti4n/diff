//! `diff-service`: independent background user process hosting `AppCore`, LCU & Live Client
//! watchers, `diff-overlay` IPC + process management, versioned UI IPC (`diff-ui-ipc-v1`),
//! single-instance locking, and system tray lifecycle.

pub mod instance;
pub mod ipc;
pub mod process;
pub mod tray;

use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use diff_core::{
    AppCore, ConfigStore, DDragonAssetStore, LocalJsonMetaProvider, MetaDataProvider,
    RemoteApiProvider,
};
use diff_ipc::{SavedNavState, UiEvent};
use diff_league::{
    FixtureStore, HybridLeagueClient, LcuHandle, MockLeagueAdapter, run_lcu_watcher,
    run_live_client_poller,
};
use diff_types::{AppEvent, AppPhase, AugmentId, OverlayCommand};
use tokio::sync::{Mutex, RwLock, broadcast, watch};
use tracing::{info, warn};

#[cfg(windows)]
pub use ipc::run_ui_ipc_server;
pub use ipc::serve_ui_connection;
pub use process::resolve_sibling_exe;

pub(crate) const UI_SPAWN_DEBOUNCE: Duration = Duration::from_millis(1200);

pub type UiLauncher = Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

pub(crate) struct UiClientGuard {
    pub(crate) state: Arc<ServiceState>,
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
    pub(crate) http_client: reqwest::Client,
    pub(crate) overlay_child: Mutex<Option<Child>>,
    pub(crate) overlay_running: AtomicBool,
    pub(crate) overlay_click_through: AtomicBool,
    pub(crate) saved_nav: RwLock<Option<SavedNavState>>,
    pub(crate) auto_closed_ui_for_game: AtomicBool,
    pub(crate) connected_ui_clients: AtomicUsize,
    bridge_started: AtomicBool,
    watchers_started: AtomicBool,
    pub(crate) shutting_down: AtomicBool,
    pub(crate) last_ui_spawn_at: std::sync::Mutex<Option<Instant>>,
    last_phase: Mutex<AppPhase>,
    pub(crate) ui_launcher: UiLauncher,
    pub(crate) shutdown_tx: watch::Sender<bool>,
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
            Arc::new(process::default_spawn_desktop_ui),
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
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(format!("diff-service/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Arc::new(Self {
            core,
            mock,
            hybrid,
            lcu,
            fixtures: FixtureStore::new(),
            overlay_tx,
            latest_overlay_cmd: Arc::new(RwLock::new(None)),
            ui_event_tx,
            http_client,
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
                Some(OverlayCommand::SyncPayload(Box::new(init_payload)));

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
                                if *phase != AppPhase::InGame {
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

                        // Only rebuild & broadcast the full OverlayPayload when an overlay process
                        // or IPC subscriber is active (avoids redundant cloning while idle).
                        if state.overlay_tx.receiver_count() > 0 || state.is_overlay_running() {
                            let payload = state.core.build_overlay_payload(&detected).await;
                            let cmd = OverlayCommand::SyncPayload(Box::new(payload));
                            *state.latest_overlay_cmd.write().await = Some(cmd.clone());
                            let _ = state.overlay_tx.send(cmd);
                        }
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
            let ov_pipe = std::env::var("DIFF_OVERLAY_PIPE")
                .ok()
                .filter(|s| !s.trim().is_empty());
            tokio::spawn(async move {
                diff_ipc::pipe::run_overlay_ipc_server_on_pipe_with_shutdown(
                    ov_pipe,
                    tx,
                    latest,
                    ov_shutdown,
                )
                .await;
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
}
