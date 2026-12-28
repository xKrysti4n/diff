use std::collections::HashMap;
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use diff_core::{
    AppCore, ConfigStore, DDragonAssetStore, LocalJsonMetaProvider, MetaDataProvider,
    RemoteApiProvider,
};
use diff_league::{
    FixtureStore, HybridLeagueClient, LcuHandle, MockLeagueAdapter, run_lcu_watcher,
    run_live_client_poller,
};
use diff_types::{
    AppEvent, AppPhase, AugmentId, AugmentInfo, AugmentRecommendation, CacheStatus, ChampionBuild,
    ChampionId, ChampionSummary, DraftState, FeedbackCategory, FeedbackSubmission, FixtureSummary,
    GameMode, ItemId, ItemInfo, LcuStatus, MockScenario, OverlayCommand, RankTier,
    RecommendedRuneEntry, Role, RuneId, RuneInfo, RunePageSetup, StateSnapshot, StaticCatalog,
    SummonerSpellId, SummonerSpellInfo, Tier, TierListEntry, TierListFilter, UserConfig,
};
use tokio::sync::{Mutex, RwLock, broadcast};
use tracing::info;

const DEFAULT_FEEDBACK_ENDPOINT: &str = "https://getdiff.pages.dev/get";
const GITHUB_LATEST_RELEASE_API: &str = "https://api.github.com/repos/xKrysti4n/diff/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, notes: Option<String>, url: Option<String> },
    Error(String),
}

#[derive(Debug, Clone)]
pub struct AppUpdateState {
    pub current_version: String,
    pub status: UpdateStatus,
}

impl Default for AppUpdateState {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_string(),
            status: UpdateStatus::Idle,
        }
    }
}

/// Minimal data boundary kept compatible with Stage 1 tests.
#[async_trait]
pub trait TierListDataService: Send + Sync {
    async fn initialize_catalog(&self, force: bool) -> Result<CacheStatus, String>;
    async fn get_catalog(&self) -> Result<StaticCatalog, String>;
    async fn get_tier_list(&self, filter: TierListFilter) -> Result<Vec<TierListEntry>, String>;
}

/// Full Stage 2 desktop backend boundary — implemented in-process over `diff-core` +
/// `diff-league` + `diff-ipc` today, and designed to swap for `diff-service` IPC in Stage 3.
#[async_trait]
pub trait DesktopBackend: TierListDataService {
    async fn get_cache_status(&self) -> Result<CacheStatus, String>;
    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<ChampionBuild, String>;
    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, String>;
    async fn analyze_draft(
        &self,
        draft: DraftState,
        target_role: Option<Role>,
    ) -> Result<DraftState, String>;
    async fn import_champion_runes(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String>;
    async fn import_champion_spells(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String>;
    async fn import_custom_setup(
        &self,
        champion_id: ChampionId,
        runes: RunePageSetup,
        spells: Option<[SummonerSpellId; 2]>,
    ) -> Result<String, String>;
    async fn get_user_config(&self) -> Result<UserConfig, String>;
    async fn update_user_config(&self, config: UserConfig) -> Result<UserConfig, String>;
    async fn get_state_snapshot(&self) -> Result<StateSnapshot, String>;
    async fn get_lcu_status(&self) -> Result<LcuStatus, String>;
    async fn list_fixtures(&self) -> Result<Vec<FixtureSummary>, String>;
    async fn replay_fixture(&self, id: String) -> Result<StateSnapshot, String>;
    async fn record_fixture(&self, name: Option<String>) -> Result<FixtureSummary, String>;
    async fn apply_mock_scenario(&self, scenario: MockScenario) -> Result<StateSnapshot, String>;
    async fn launch_overlay(&self) -> Result<String, String>;
    async fn stop_overlay(&self) -> Result<String, String>;
    async fn toggle_overlay_click_through(&self) -> Result<bool, String>;
    fn is_overlay_running(&self) -> bool;
    async fn submit_feedback(&self, submission: FeedbackSubmission) -> Result<(), String>;
    async fn check_for_updates(&self) -> UpdateStatus;
    async fn subscribe_events(&self) -> Result<broadcast::Receiver<AppEvent>, String>;
    fn shutdown_overlay_sync(&self);
}

struct DesktopCoreRuntime {
    core: Arc<AppCore>,
    mock: Arc<MockLeagueAdapter>,
    hybrid: Arc<HybridLeagueClient>,
    lcu: LcuHandle,
    fixtures: FixtureStore,
    overlay_tx: broadcast::Sender<OverlayCommand>,
    overlay_child: Mutex<Option<Child>>,
    overlay_running: AtomicBool,
    overlay_click_through: AtomicBool,
}

/// In-process backend backed by `diff-core`, `diff-league`, and `diff-ipc`.
/// Lazily constructs `AppCore` on a blocking worker thread so the GPUI window opens
/// immediately without blocking startup on `meta-dataset.json`.
pub struct LocalCoreDataService {
    rt: tokio::sync::OnceCell<Arc<DesktopCoreRuntime>>,
    background_watchers: bool,
}

impl LocalCoreDataService {
    pub fn new() -> Self {
        Self {
            rt: tokio::sync::OnceCell::new(),
            background_watchers: true,
        }
    }

    /// Lightweight constructor for automated tests (disables background LCU/IPC loops).
    pub fn for_testing() -> Self {
        Self {
            rt: tokio::sync::OnceCell::new(),
            background_watchers: false,
        }
    }

    pub fn from_core(core: Arc<AppCore>) -> Self {
        let lcu = LcuHandle::new();
        let mock = Arc::new(MockLeagueAdapter::new());
        let hybrid = Arc::new(HybridLeagueClient::new(lcu.clone(), mock.clone(), true));
        let (overlay_tx, _) = broadcast::channel::<OverlayCommand>(64);
        let runtime = Arc::new(DesktopCoreRuntime {
            core,
            mock,
            hybrid,
            lcu,
            fixtures: FixtureStore::new(),
            overlay_tx,
            overlay_child: Mutex::new(None),
            overlay_running: AtomicBool::new(false),
            overlay_click_through: AtomicBool::new(false),
        });
        let cell = tokio::sync::OnceCell::new();
        let _ = cell.set(runtime);
        Self {
            rt: cell,
            background_watchers: false,
        }
    }

    async fn runtime(&self) -> Result<&Arc<DesktopCoreRuntime>, String> {
        let start_watchers = self.background_watchers;
        self.rt
            .get_or_try_init(|| async move {
                let runtime = tokio::task::spawn_blocking(move || {
                    let initial_cfg = ConfigStore::new().load();
                    let local_meta: Arc<dyn MetaDataProvider> =
                        Arc::new(LocalJsonMetaProvider::new());
                    let meta_provider: Arc<dyn MetaDataProvider> =
                        match initial_cfg.meta_server_url.as_deref() {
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
                        if start_watchers {
                            initial_cfg.mock_mode
                        } else {
                            true
                        },
                    ));
                    let core = Arc::new(AppCore::new(meta_provider, asset_store, hybrid.clone()));
                    let (overlay_tx, _) = broadcast::channel::<OverlayCommand>(64);
                    Arc::new(DesktopCoreRuntime {
                        core,
                        mock,
                        hybrid,
                        lcu,
                        fixtures: FixtureStore::new(),
                        overlay_tx,
                        overlay_child: Mutex::new(None),
                        overlay_running: AtomicBool::new(false),
                        overlay_click_through: AtomicBool::new(false),
                    })
                })
                .await
                .map_err(|e| format!("Failed to initialize diff-core: {e}"))?;

                if start_watchers {
                    let core_events = runtime.core.clone();
                    let ipc_tx = runtime.overlay_tx.clone();
                    let latest_cmd: Arc<RwLock<Option<OverlayCommand>>> =
                        Arc::new(RwLock::new(None));

                    // Forward EventBus events into OverlayCommand payloads for diff-overlay
                    let latest_writer = latest_cmd.clone();
                    let mut rx = runtime.core.bus.subscribe_events();
                    tokio::spawn(async move {
                        let mut detected: Vec<AugmentId> = Vec::new();
                        let init_payload = core_events.build_overlay_payload(&detected).await;
                        *latest_writer.write().await =
                            Some(OverlayCommand::SyncPayload(init_payload));

                        while let Ok(event) = rx.recv().await {
                            match &event {
                                AppEvent::AugmentOptionsDetected { options } => {
                                    detected = options.clone();
                                }
                                AppEvent::PhaseChanged { phase }
                                    if *phase == AppPhase::Disconnected =>
                                {
                                    detected.clear();
                                }
                                _ => {}
                            }
                            let payload = core_events.build_overlay_payload(&detected).await;
                            let cmd = OverlayCommand::SyncPayload(payload);
                            *latest_writer.write().await = Some(cmd.clone());
                            let _ = ipc_tx.send(cmd);
                        }
                    });

                    // Start LCU lockfile watcher & Live Client poller
                    let core_lcu = runtime.core.clone();
                    let lcu_handle = runtime.lcu.clone();
                    tokio::spawn(async move {
                        run_lcu_watcher(core_lcu, lcu_handle).await;
                    });

                    let core_live = runtime.core.clone();
                    tokio::spawn(async move {
                        run_live_client_poller(core_live).await;
                    });

                    #[cfg(windows)]
                    {
                        let ipc_tx_srv = runtime.overlay_tx.clone();
                        tokio::spawn(async move {
                            diff_ipc::pipe::run_overlay_ipc_server(ipc_tx_srv, latest_cmd).await;
                        });
                    }
                }

                Ok::<_, String>(runtime)
            })
            .await
    }
}

impl Default for LocalCoreDataService {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TierListDataService for LocalCoreDataService {
    async fn initialize_catalog(&self, force: bool) -> Result<CacheStatus, String> {
        self.runtime()
            .await?
            .core
            .initialize_catalog(force)
            .await
            .map_err(|e| e.to_string())
    }

    async fn get_catalog(&self) -> Result<StaticCatalog, String> {
        Ok(self.runtime().await?.core.get_catalog().await)
    }

    async fn get_tier_list(&self, filter: TierListFilter) -> Result<Vec<TierListEntry>, String> {
        self.runtime()
            .await?
            .core
            .get_tier_list(&filter)
            .await
            .map_err(|e| e.to_string())
    }
}

#[async_trait]
impl DesktopBackend for LocalCoreDataService {
    async fn get_cache_status(&self) -> Result<CacheStatus, String> {
        Ok(self.runtime().await?.core.get_cache_status().await)
    }

    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<ChampionBuild, String> {
        self.runtime()
            .await?
            .core
            .get_champion_build(champion_id, mode, role)
            .await
            .map_err(|e| e.to_string())
    }

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, String> {
        self.runtime()
            .await?
            .core
            .get_augment_tier_list(champion_id)
            .await
            .map_err(|e| e.to_string())
    }

    async fn analyze_draft(
        &self,
        draft: DraftState,
        target_role: Option<Role>,
    ) -> Result<DraftState, String> {
        Ok(self
            .runtime()
            .await?
            .core
            .analyze_draft(&draft, target_role)
            .await)
    }

    async fn import_champion_runes(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String> {
        self.runtime()
            .await?
            .core
            .import_champion_runes(champion_id, mode, role)
            .await
            .map_err(|e| e.to_string())
    }

    async fn import_champion_spells(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    ) -> Result<String, String> {
        self.runtime()
            .await?
            .core
            .import_champion_spells(champion_id, mode, role)
            .await
            .map_err(|e| e.to_string())
    }

    async fn import_custom_setup(
        &self,
        champion_id: ChampionId,
        runes: RunePageSetup,
        spells: Option<[SummonerSpellId; 2]>,
    ) -> Result<String, String> {
        self.runtime()
            .await?
            .core
            .import_custom_setup(champion_id, runes, spells)
            .await
            .map_err(|e| e.to_string())
    }

    async fn get_user_config(&self) -> Result<UserConfig, String> {
        Ok(self.runtime().await?.core.get_config().await)
    }

    async fn update_user_config(&self, config: UserConfig) -> Result<UserConfig, String> {
        let rt = self.runtime().await?;
        rt.hybrid.set_mock_mode(config.mock_mode);
        rt.core
            .update_config(config)
            .await
            .map_err(|e| e.to_string())
    }

    async fn get_state_snapshot(&self) -> Result<StateSnapshot, String> {
        Ok(self.runtime().await?.core.snapshot())
    }

    async fn get_lcu_status(&self) -> Result<LcuStatus, String> {
        Ok(self.runtime().await?.lcu.status().await)
    }

    async fn list_fixtures(&self) -> Result<Vec<FixtureSummary>, String> {
        Ok(self.runtime().await?.fixtures.list())
    }

    async fn replay_fixture(&self, id: String) -> Result<StateSnapshot, String> {
        let rt = self.runtime().await?;
        rt.fixtures
            .replay(&id, &rt.core.bus)
            .map_err(|e| e.to_string())
    }

    async fn record_fixture(&self, name: Option<String>) -> Result<FixtureSummary, String> {
        let rt = self.runtime().await?;
        let client = rt
            .lcu
            .client()
            .await
            .ok_or_else(|| "League Client is not running (lockfile not found)".to_string())?;
        rt.fixtures
            .record_from_lcu(&client, name.as_deref())
            .await
            .map_err(|e| e.to_string())
    }

    async fn apply_mock_scenario(&self, scenario: MockScenario) -> Result<StateSnapshot, String> {
        let rt = self.runtime().await?;
        Ok(rt.mock.apply_scenario(scenario, &rt.core.bus))
    }

    async fn launch_overlay(&self) -> Result<String, String> {
        let rt = self.runtime().await?;
        let mut guard = rt.overlay_child.lock().await;
        if let Some(child) = guard.as_mut() {
            if child.try_wait().ok().flatten().is_none() {
                rt.overlay_running.store(true, Ordering::Relaxed);
                return Ok("Overlay is already running".into());
            }
        }
        let exe_name = if cfg!(windows) {
            "diff-overlay.exe"
        } else {
            "diff-overlay"
        };
        let sibling = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join(exe_name)));
        let binary = sibling
            .filter(|p| p.is_file())
            .unwrap_or_else(|| std::path::PathBuf::from(exe_name));

        let child = Command::new(&binary).spawn().map_err(|e| {
            format!(
                "Failed to launch {} ({e}). Build it first with `cargo build -p diff-overlay`.",
                binary.display()
            )
        })?;
        info!(pid = child.id(), path = %binary.display(), "Launched diff-overlay process");
        *guard = Some(child);
        rt.overlay_running.store(true, Ordering::Relaxed);
        Ok("Launched native diff-overlay".into())
    }

    async fn stop_overlay(&self) -> Result<String, String> {
        let rt = self.runtime().await?;
        let _ = rt.overlay_tx.send(OverlayCommand::Shutdown);
        let mut guard = rt.overlay_child.lock().await;
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        rt.overlay_running.store(false, Ordering::Relaxed);
        Ok("Stopped diff-overlay".into())
    }

    async fn toggle_overlay_click_through(&self) -> Result<bool, String> {
        let rt = self.runtime().await?;
        let _ = rt.overlay_tx.send(OverlayCommand::ToggleClickThrough);
        let next = !rt.overlay_click_through.load(Ordering::Relaxed);
        rt.overlay_click_through.store(next, Ordering::Relaxed);
        Ok(next)
    }

    fn is_overlay_running(&self) -> bool {
        self.rt
            .get()
            .map(|r| r.overlay_running.load(Ordering::Relaxed))
            .unwrap_or(false)
    }

    async fn submit_feedback(&self, submission: FeedbackSubmission) -> Result<(), String> {
        let message = submission.message.trim();
        if message.is_empty() {
            return Err("Feedback message cannot be empty.".into());
        }
        let rt = self.runtime().await?;
        let (category_key, label, color) = match submission.category {
            FeedbackCategory::Bug => ("bug", "Bug Report", 0xe57373u32),
            FeedbackCategory::Feature => ("feature", "Feature Request", 0x4ade80u32),
            FeedbackCategory::Ui => ("ui", "UI / UX", 0x60a5fau32),
            FeedbackCategory::Data => ("data", "Data / Builds", 0xe6b968u32),
            FeedbackCategory::Other => ("other", "Feedback", 0xa1a1aau32),
        };
        let author_name = submission
            .author
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(80).collect::<String>())
            .unwrap_or_else(|| "Anonymous".into());
        let description: String = message.chars().take(4000).collect();

        let diagnostics = if submission.include_diagnostics {
            let snap = rt.core.snapshot();
            let lcu = rt.lcu.status().await;
            Some(serde_json::json!({
                "appVersion": env!("CARGO_PKG_VERSION"),
                "patch": snap.patch,
                "phase": format!("{:?}", snap.phase),
                "mode": if snap.mock_mode { "Mock" } else { "Live" },
                "lcu": if lcu.connected {
                    format!("Connected (:{})", lcu.port.unwrap_or_default())
                } else {
                    "Disconnected".into()
                },
                "os": format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
            }))
        } else {
            None
        };

        let cfg = rt.core.get_config().await;
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .map_err(|_| "Failed to prepare feedback request.".to_string())?;

        if let Some(webhook_url) = cfg
            .feedback_webhook_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if !webhook_url.starts_with("https://discord.com/api/webhooks/")
                && !webhook_url.starts_with("https://discordapp.com/api/webhooks/")
            {
                return Err(
                    "Invalid Discord webhook URL (must start with https://discord.com/api/webhooks/)."
                        .into(),
                );
            }
            let payload = serde_json::json!({
                "username": "diff Feedback",
                "allowed_mentions": { "parse": [] },
                "embeds": [{
                    "title": label,
                    "description": description,
                    "color": color,
                    "fields": [{ "name": "From", "value": author_name, "inline": true }],
                    "footer": { "text": "diff GPUI Desktop" }
                }]
            });
            let resp = client
                .post(webhook_url)
                .json(&payload)
                .send()
                .await
                .map_err(|_| "Failed to reach Discord. Check your connection.".to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Discord rejected feedback (HTTP {}).", resp.status().as_u16()));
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
            return Err(format!("Feedback service returned HTTP {}.", resp.status().as_u16()));
        }
        Ok(())
    }

    async fn check_for_updates(&self) -> UpdateStatus {
        let client = match reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .user_agent("diff-desktop/0.1")
            .build()
        {
            Ok(c) => c,
            Err(e) => return UpdateStatus::Error(e.to_string()),
        };

        let resp = match client.get(GITHUB_LATEST_RELEASE_API).send().await {
            Ok(r) => r,
            Err(e) => return UpdateStatus::Error(format!("Update check failed: {e}")),
        };
        if !resp.status().is_success() {
            return UpdateStatus::UpToDate;
        }
        let body: serde_json::Value = match resp.json().await {
            Ok(v) => v,
            Err(_) => return UpdateStatus::UpToDate,
        };
        let tag = body
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim_start_matches('v');
        let current = env!("CARGO_PKG_VERSION");
        if tag.is_empty() || tag == current {
            UpdateStatus::UpToDate
        } else {
            let notes = body.get("body").and_then(|v| v.as_str()).map(str::to_string);
            let url = body
                .get("html_url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            UpdateStatus::Available {
                version: tag.to_string(),
                notes,
                url,
            }
        }
    }

    async fn subscribe_events(&self) -> Result<broadcast::Receiver<AppEvent>, String> {
        Ok(self.runtime().await?.core.bus.subscribe_events())
    }

    fn shutdown_overlay_sync(&self) {
        if let Some(rt) = self.rt.get() {
            let _ = rt.overlay_tx.send(OverlayCommand::Shutdown);
            if let Ok(mut guard) = rt.overlay_child.try_lock() {
                if let Some(mut child) = guard.take() {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            rt.overlay_running.store(false, Ordering::Relaxed);
        }
    }
}

/// Full indexed static catalog matching `apps/diff-app/src/lib/catalog.ts`.
#[derive(Debug, Clone, Default)]
pub struct CatalogIndex {
    pub patch: String,
    pub champions: HashMap<ChampionId, ChampionSummary>,
    pub champion_list: Vec<ChampionSummary>,
    pub items: HashMap<ItemId, ItemInfo>,
    pub runes: HashMap<RuneId, RuneInfo>,
    pub runes_by_style: HashMap<u32, Vec<RuneInfo>>,
    pub summoner_spells: HashMap<SummonerSpellId, SummonerSpellInfo>,
    pub augments: HashMap<AugmentId, AugmentInfo>,
    pub recommended_runes_by_champion: HashMap<ChampionId, Vec<RecommendedRuneEntry>>,
}

impl CatalogIndex {
    pub fn from_static(catalog: &StaticCatalog) -> Self {
        let mut champion_list = catalog.champions.clone();
        champion_list.sort_by(|a, b| a.name.cmp(&b.name));
        let champions = champion_list.iter().cloned().map(|c| (c.id, c)).collect();
        let items = catalog.items.iter().cloned().map(|i| (i.id, i)).collect();
        let runes = catalog.runes.iter().cloned().map(|r| (r.id, r)).collect();
        let mut runes_by_style: HashMap<u32, Vec<RuneInfo>> = HashMap::new();
        for r in &catalog.runes {
            runes_by_style.entry(r.style_id).or_default().push(r.clone());
        }
        let summoner_spells = catalog
            .summoner_spells
            .iter()
            .cloned()
            .map(|s| (s.id, s))
            .collect();
        let augments = catalog
            .augments
            .iter()
            .cloned()
            .map(|a| (a.id, a))
            .collect();
        let mut recommended_runes_by_champion: HashMap<ChampionId, Vec<RecommendedRuneEntry>> =
            HashMap::new();
        for rec in &catalog.recommended_runes {
            recommended_runes_by_champion
                .entry(rec.champion_id)
                .or_default()
                .push(rec.clone());
        }

        Self {
            patch: catalog.patch.clone(),
            champions,
            champion_list,
            items,
            runes,
            runes_by_style,
            summoner_spells,
            augments,
            recommended_runes_by_champion,
        }
    }

    pub fn champion_name(&self, id: ChampionId) -> String {
        self.champions
            .get(&id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("#{}", id.0))
    }

    pub fn champion_icon(&self, id: ChampionId) -> Option<&str> {
        self.champions.get(&id).map(|c| c.icon_url.as_str())
    }

    pub fn champion_splash_url(&self, id: ChampionId) -> Option<String> {
        let key = &self.champions.get(&id)?.key;
        Some(format!(
            "https://ddragon.leagueoflegends.com/cdn/img/champion/splash/{key}_0.jpg"
        ))
    }

    pub fn ability_icon_url(&self, id: ChampionId, skill: diff_types::SkillKey) -> Option<String> {
        let key = &self.champions.get(&id)?.key;
        let parts: Vec<&str> = self.patch.split('.').collect();
        let patch = if parts.len() >= 3 {
            self.patch.clone()
        } else if parts.len() == 2 {
            format!("{}.{}.1", parts[0], parts[1])
        } else {
            "16.24.1".to_string()
        };
        let file = if key == "Ryze" && skill == diff_types::SkillKey::Q {
            "RyzeQWrapper.png".to_string()
        } else {
            format!("{key}{skill:?}.png")
        };
        Some(format!(
            "https://ddragon.leagueoflegends.com/cdn/{patch}/img/spell/{file}"
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortField {
    WinRate,
    PickRate,
    BanRate,
    Matches,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Desc,
    Asc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewStyle {
    Board,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMenu {
    Mode,
    Rank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChampionSelectedEvent {
    pub champion_id: ChampionId,
    pub role: Option<Role>,
    pub mode: GameMode,
}

#[derive(Debug, Clone)]
pub struct RankedEntry {
    pub pos: usize,
    pub entry: TierListEntry,
}

#[derive(Debug, Clone)]
pub struct TierPack {
    pub tier: Tier,
    pub entries: Vec<RankedEntry>,
}

#[derive(Debug, Clone)]
pub struct VirtualTableRow {
    pub tier: Tier,
    pub is_first_in_tier: bool,
    pub is_last_in_tier: bool,
    pub item: RankedEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscapeAction {
    ClosedMenu,
    ClearedSearch,
    BlurSearch,
    Nothing,
}

pub const MODES: [GameMode; 4] = [
    GameMode::RankedSolo,
    GameMode::Aram,
    GameMode::AramMayhem,
    GameMode::Arena,
];

pub const ROLES_ALL: [Option<Role>; 6] = [
    None,
    Some(Role::Top),
    Some(Role::Jungle),
    Some(Role::Mid),
    Some(Role::Adc),
    Some(Role::Support),
];

pub const ROLES_FIVE: [Role; 5] = [
    Role::Top,
    Role::Jungle,
    Role::Mid,
    Role::Adc,
    Role::Support,
];

pub const RANKS: [(RankTier, &str); 4] = [
    (RankTier::EmeraldPlus, "Emerald+"),
    (RankTier::DiamondPlus, "Diamond+"),
    (RankTier::MasterPlus, "Master+"),
    (RankTier::All, "All ranks"),
];

pub fn mode_label(mode: GameMode) -> &'static str {
    match mode {
        GameMode::RankedSolo => "Ranked Solo",
        GameMode::Aram => "ARAM",
        GameMode::AramMayhem => "ARAM Mayhem",
        GameMode::Arena => "Arena",
        GameMode::Normal => "Normal",
    }
}

pub fn mode_icon_path(mode: GameMode) -> &'static str {
    match mode {
        GameMode::RankedSolo | GameMode::Normal => "diff/icon-swords.svg",
        GameMode::Aram => "diff/icon-snowflake.svg",
        GameMode::AramMayhem => "diff/icon-flame.svg",
        GameMode::Arena => "diff/icon-hexagon.svg",
    }
}

pub fn role_display(role: Role) -> &'static str {
    match role {
        Role::Top => "Top",
        Role::Jungle => "Jungle",
        Role::Mid => "Mid",
        Role::Adc => "Bot",
        Role::Support => "Support",
    }
}

/// `roleLabel()` from `lib/format.ts` (used by Champion, Draft and Augments views).
pub fn role_label(role: Role) -> &'static str {
    match role {
        Role::Top => "Top",
        Role::Jungle => "Jungle",
        Role::Mid => "Mid",
        Role::Adc => "ADC",
        Role::Support => "Support",
    }
}

pub fn role_icon_path(role: Role) -> &'static str {
    match role {
        Role::Top => "diff/role-top.svg",
        Role::Jungle => "diff/role-jungle.svg",
        Role::Mid => "diff/role-mid.svg",
        Role::Adc => "diff/role-adc.svg",
        Role::Support => "diff/role-support.svg",
    }
}

pub fn rank_label(rank: RankTier) -> &'static str {
    match rank {
        RankTier::EmeraldPlus => "Emerald+",
        RankTier::DiamondPlus => "Diamond+",
        RankTier::MasterPlus => "Master+",
        RankTier::All => "All ranks",
    }
}

pub fn rank_crest_path(rank: RankTier) -> &'static str {
    match rank {
        RankTier::EmeraldPlus => "diff/crest-emerald.svg",
        RankTier::DiamondPlus => "diff/crest-diamond.svg",
        RankTier::MasterPlus => "diff/crest-master.svg",
        RankTier::All => "diff/crest-unranked.svg",
    }
}

pub fn tier_label(tier: Tier) -> &'static str {
    match tier {
        Tier::SPlus => "S+",
        Tier::S => "S",
        Tier::A => "A",
        Tier::B => "B",
        Tier::C => "C",
        Tier::D => "D",
    }
}

pub fn normalize_query(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|&ch| ch != ' ' && ch != '\'' && ch != '\u{2019}')
        .collect()
}

pub fn fmt_pct(value: f32) -> String {
    if value.is_nan() {
        "—".into()
    } else {
        format!("{value:.1}%")
    }
}

pub fn fmt_delta(value: f32) -> String {
    if value.is_nan() {
        "—".into()
    } else if value > 0.0 {
        format!("+{value:.1}%")
    } else {
        format!("{value:.1}%")
    }
}

pub fn fmt_int(value: u32) -> String {
    let s = value.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn fmt_compact_games(games: u32) -> String {
    if games == 0 {
        "—".into()
    } else if games >= 100_000 {
        format!("{}k", games / 1_000)
    } else if games >= 1_000 {
        format!("{:.1}k", games as f32 / 1_000.0)
    } else {
        fmt_int(games)
    }
}

pub fn strip_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Pure, UI-framework-agnostic state & logic for Tier List.
#[derive(Debug, Clone)]
pub struct TierListModel {
    pub mode: GameMode,
    pub rank: RankTier,
    pub role: Option<Role>,
    pub view_style: ViewStyle,
    pub search: String,
    pub sort_field: Option<SortField>,
    pub sort_dir: SortDir,
    pub open_menu: Option<OpenMenu>,
    pub loading: bool,
    pub error: Option<String>,
    pub request_seq: u64,
    pub entries: Vec<TierListEntry>,
    pub base_ranked: Vec<RankedEntry>,
    pub rows: Vec<RankedEntry>,
    pub packs: Vec<TierPack>,
    pub table_rows: Vec<VirtualTableRow>,
    pub last_selected: Option<ChampionSelectedEvent>,
}

impl Default for TierListModel {
    fn default() -> Self {
        Self {
            mode: GameMode::RankedSolo,
            rank: RankTier::EmeraldPlus,
            role: None,
            view_style: ViewStyle::Board,
            search: String::new(),
            sort_field: None,
            sort_dir: SortDir::Desc,
            open_menu: None,
            loading: true,
            error: None,
            request_seq: 0,
            entries: Vec::new(),
            base_ranked: Vec::new(),
            rows: Vec::new(),
            packs: Vec::new(),
            table_rows: Vec::new(),
            last_selected: None,
        }
    }
}

impl TierListModel {
    pub fn is_ranked(&self) -> bool {
        self.mode == GameMode::RankedSolo
    }

    pub fn is_board(&self) -> bool {
        self.view_style == ViewStyle::Board
    }

    pub fn is_matrix(&self) -> bool {
        self.is_board() && self.is_ranked() && self.role.is_none()
    }

    pub fn begin_request(&mut self) -> (u64, TierListFilter) {
        self.request_seq = self.request_seq.wrapping_add(1);
        self.loading = true;
        self.error = None;
        let filter = TierListFilter {
            mode: self.mode,
            role: None,
            rank: self.rank,
            search: None,
        };
        (self.request_seq, filter)
    }

    pub fn apply_response(
        &mut self,
        seq: u64,
        result: Result<Vec<TierListEntry>, String>,
        catalog: &CatalogIndex,
    ) -> bool {
        if seq != self.request_seq {
            return false;
        }
        self.loading = false;
        match result {
            Ok(entries) => {
                self.error = None;
                self.entries = entries;
                self.rebuild_base_ranked();
                self.recompute_view(catalog);
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
        true
    }

    pub fn select_mode(&mut self, mode: GameMode, catalog: &CatalogIndex) -> bool {
        self.open_menu = None;
        if self.mode == mode {
            return false;
        }
        self.mode = mode;
        self.role = None;
        self.search.clear();
        self.sort_field = None;
        self.sort_dir = SortDir::Desc;
        self.recompute_view(catalog);
        true
    }

    pub fn select_rank(&mut self, rank: RankTier) -> bool {
        self.open_menu = None;
        if self.rank == rank {
            return false;
        }
        self.rank = rank;
        true
    }

    pub fn select_role(&mut self, role: Option<Role>, catalog: &CatalogIndex) {
        self.role = role;
        self.recompute_view(catalog);
    }

    pub fn set_view_style(&mut self, style: ViewStyle, catalog: &CatalogIndex) {
        if self.view_style != style {
            self.view_style = style;
            self.recompute_view(catalog);
        }
    }

    pub fn set_search(&mut self, query: String, catalog: &CatalogIndex) {
        if self.search != query {
            self.search = query;
            self.recompute_view(catalog);
        }
    }

    pub fn toggle_sort(&mut self, field: SortField, catalog: &CatalogIndex) {
        if self.sort_field != Some(field) {
            self.sort_field = Some(field);
            self.sort_dir = SortDir::Desc;
        } else if self.sort_dir == SortDir::Desc {
            self.sort_dir = SortDir::Asc;
        } else {
            self.sort_field = None;
            self.sort_dir = SortDir::Desc;
        }
        self.recompute_view(catalog);
    }

    pub fn reset_filters(&mut self, catalog: &CatalogIndex) {
        self.role = None;
        self.search.clear();
        self.sort_field = None;
        self.sort_dir = SortDir::Desc;
        self.recompute_view(catalog);
    }

    pub fn drill_into_role(&mut self, role: Role, catalog: &CatalogIndex) {
        self.role = Some(role);
        self.view_style = ViewStyle::Table;
        self.recompute_view(catalog);
    }

    pub fn select_champion(
        &mut self,
        champion_id: ChampionId,
        role: Option<Role>,
    ) -> ChampionSelectedEvent {
        let evt = ChampionSelectedEvent {
            champion_id,
            role,
            mode: self.mode,
        };
        self.last_selected = Some(evt);
        evt
    }

    pub fn select_first_result(&mut self) -> Option<ChampionSelectedEvent> {
        let first = self.rows.first()?;
        let cid = first.entry.champion_id;
        let role = first.entry.role;
        Some(self.select_champion(cid, role))
    }

    pub fn handle_escape(&mut self, search_focused: bool, catalog: &CatalogIndex) -> EscapeAction {
        if self.open_menu.is_some() {
            self.open_menu = None;
            return EscapeAction::ClosedMenu;
        }
        if !self.search.is_empty() {
            self.search.clear();
            self.recompute_view(catalog);
            return EscapeAction::ClearedSearch;
        }
        if search_focused {
            return EscapeAction::BlurSearch;
        }
        EscapeAction::Nothing
    }

    fn rebuild_base_ranked(&mut self) {
        let mut copy = self.entries.clone();
        copy.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
                .then_with(|| b.matches.cmp(&a.matches))
                .then_with(|| a.champion_id.0.cmp(&b.champion_id.0))
        });
        self.base_ranked = copy
            .into_iter()
            .enumerate()
            .map(|(i, entry)| RankedEntry { pos: i + 1, entry })
            .collect();
    }

    pub fn recompute_view(&mut self, catalog: &CatalogIndex) {
        let needle = normalize_query(self.search.trim());
        let is_ranked = self.is_ranked();
        let role_filter = self.role;

        let mut filtered: Vec<RankedEntry> = self
            .base_ranked
            .iter()
            .filter(|r| {
                if is_ranked && role_filter.is_some() && r.entry.role != role_filter {
                    return false;
                }
                if !needle.is_empty() {
                    let name = normalize_query(&catalog.champion_name(r.entry.champion_id));
                    if !name.contains(&needle) {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();

        if !self.is_board() {
            if let Some(field) = self.sort_field {
                let dir = self.sort_dir;
                filtered.sort_by(|a, b| {
                    let cmp = match field {
                        SortField::WinRate => b.entry.win_rate.total_cmp(&a.entry.win_rate),
                        SortField::PickRate => b.entry.pick_rate.total_cmp(&a.entry.pick_rate),
                        SortField::BanRate => b.entry.ban_rate.total_cmp(&a.entry.ban_rate),
                        SortField::Matches => b.entry.matches.cmp(&a.entry.matches),
                    };
                    let directed = match dir {
                        SortDir::Desc => cmp,
                        SortDir::Asc => cmp.reverse(),
                    };
                    directed.then_with(|| a.pos.cmp(&b.pos))
                });
            }
        }

        let mut packs: Vec<TierPack> = Vec::new();
        for item in &filtered {
            if let Some(last) = packs.last_mut() {
                if last.tier == item.entry.tier {
                    last.entries.push(item.clone());
                    continue;
                }
            }
            packs.push(TierPack {
                tier: item.entry.tier,
                entries: vec![item.clone()],
            });
        }

        let mut table_rows = Vec::with_capacity(filtered.len());
        for pack in &packs {
            let len = pack.entries.len();
            for (idx, item) in pack.entries.iter().enumerate() {
                table_rows.push(VirtualTableRow {
                    tier: pack.tier,
                    is_first_in_tier: idx == 0,
                    is_last_in_tier: idx + 1 == len,
                    item: item.clone(),
                });
            }
        }

        self.rows = filtered;
        self.packs = packs;
        self.table_rows = table_rows;
    }
}
