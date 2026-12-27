use std::process::{Child, Command};
use std::sync::Arc;

use diff_core::{
    AppCore, ConfigStore, DDragonAssetStore, LocalJsonMetaProvider, MetaDataProvider,
    RemoteApiProvider,
};
use diff_league::{
    run_lcu_watcher, run_live_client_poller, FixtureStore, HybridLeagueClient, LcuHandle,
    MockLeagueAdapter,
};
use diff_types::{
    AppEvent, AugmentId, AugmentRecommendation, CacheStatus, ChampionBuild, ChampionId, DraftState,
    FeedbackCategory, FeedbackSubmission, FixtureSummary, GameMode, LcuStatus, MockScenario,
    OverlayCommand, Role, RunePageSetup, StateSnapshot, StaticCatalog, SummonerSpellId,
    TierListEntry, TierListFilter, UserConfig,
};
use serde::Serialize;
#[cfg(any(debug_assertions, test))]
use specta_typescript::Typescript;
use tauri::{Manager, State};
use tauri_specta::{collect_commands, collect_events, Builder, Event};
use tokio::sync::{broadcast, Mutex, RwLock};
use tracing::{info, warn};

pub struct AppRuntime {
    pub core: Arc<AppCore>,
    pub mock: Arc<MockLeagueAdapter>,
    pub hybrid: Arc<HybridLeagueClient>,
    pub lcu: LcuHandle,
    pub fixtures: FixtureStore,
    pub overlay_tx: broadcast::Sender<OverlayCommand>,
    pub overlay_child: Mutex<Option<Child>>,
}

#[derive(Debug, Clone, Serialize, specta::Type, tauri_specta::Event)]
pub struct DiffAppEvent(pub AppEvent);

#[tauri::command]
async fn get_catalog(state: State<'_, AppRuntime>) -> Result<StaticCatalog, String> {
    Ok(state.core.get_catalog().await)
}

#[tauri::command]
async fn refresh_catalog(
    force: bool,
    state: State<'_, AppRuntime>,
) -> Result<CacheStatus, String> {
    state
        .core
        .initialize_catalog(force)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_cache_status(state: State<'_, AppRuntime>) -> Result<CacheStatus, String> {
    Ok(state.core.get_cache_status().await)
}

#[tauri::command]
async fn get_state_snapshot(state: State<'_, AppRuntime>) -> Result<StateSnapshot, String> {
    Ok(state.core.snapshot())
}

#[tauri::command]
async fn get_tier_list(
    filter: TierListFilter,
    state: State<'_, AppRuntime>,
) -> Result<Vec<TierListEntry>, String> {
    state
        .core
        .get_tier_list(&filter)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_champion_build(
    champion_id: ChampionId,
    mode: GameMode,
    role: Option<Role>,
    state: State<'_, AppRuntime>,
) -> Result<ChampionBuild, String> {
    state
        .core
        .get_champion_build(champion_id, mode, role)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_augment_tier_list(
    champion_id: Option<ChampionId>,
    state: State<'_, AppRuntime>,
) -> Result<Vec<AugmentRecommendation>, String> {
    state
        .core
        .get_augment_tier_list(champion_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_champion_runes(
    champion_id: ChampionId,
    mode: GameMode,
    role: Option<Role>,
    state: State<'_, AppRuntime>,
) -> Result<String, String> {
    state
        .core
        .import_champion_runes(champion_id, mode, role)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_champion_spells(
    champion_id: ChampionId,
    mode: GameMode,
    role: Option<Role>,
    state: State<'_, AppRuntime>,
) -> Result<String, String> {
    state
        .core
        .import_champion_spells(champion_id, mode, role)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn import_custom_setup(
    champion_id: ChampionId,
    runes: RunePageSetup,
    spells: Option<[SummonerSpellId; 2]>,
    state: State<'_, AppRuntime>,
) -> Result<String, String> {
    state
        .core
        .import_custom_setup(champion_id, runes, spells)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_user_config(state: State<'_, AppRuntime>) -> Result<UserConfig, String> {
    Ok(state.core.get_config().await)
}

#[tauri::command]
async fn update_user_config(
    config: UserConfig,
    state: State<'_, AppRuntime>,
) -> Result<UserConfig, String> {
    state.hybrid.set_mock_mode(config.mock_mode);
    state
        .core
        .update_config(config)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn apply_mock_scenario(
    scenario: MockScenario,
    state: State<'_, AppRuntime>,
) -> Result<StateSnapshot, String> {
    Ok(state.mock.apply_scenario(scenario, &state.core.bus))
}

#[tauri::command]
async fn get_lcu_status(state: State<'_, AppRuntime>) -> Result<LcuStatus, String> {
    Ok(state.lcu.status().await)
}

#[tauri::command]
async fn list_lcu_fixtures(state: State<'_, AppRuntime>) -> Result<Vec<FixtureSummary>, String> {
    Ok(state.fixtures.list())
}

#[tauri::command]
async fn replay_lcu_fixture(
    fixture_id: String,
    state: State<'_, AppRuntime>,
) -> Result<StateSnapshot, String> {
    state
        .fixtures
        .replay(&fixture_id, &state.core.bus)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn record_lcu_fixture(
    name: Option<String>,
    state: State<'_, AppRuntime>,
) -> Result<FixtureSummary, String> {
    let client = state
        .lcu
        .client()
        .await
        .ok_or_else(|| "League Client is not running (lockfile not found)".to_string())?;

    state
        .fixtures
        .record_from_lcu(&client, name.as_deref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn launch_overlay(state: State<'_, AppRuntime>) -> Result<String, String> {
    let mut guard = state.overlay_child.lock().await;
    if let Some(child) = guard.as_mut() {
        if child.try_wait().ok().flatten().is_none() {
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
    Ok("Launched native diff-overlay".into())
}

#[tauri::command]
async fn stop_overlay(state: State<'_, AppRuntime>) -> Result<String, String> {
    let _ = state.overlay_tx.send(OverlayCommand::Shutdown);
    let mut guard = state.overlay_child.lock().await;
    if let Some(mut child) = guard.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Ok("Stopped diff-overlay".into())
}

#[tauri::command]
async fn send_overlay_command(
    command: OverlayCommand,
    state: State<'_, AppRuntime>,
) -> Result<(), String> {
    let _ = state.overlay_tx.send(command);
    Ok(())
}

#[tauri::command]
async fn analyze_draft(
    draft: DraftState,
    target_role: Option<Role>,
    state: State<'_, AppRuntime>,
) -> Result<DraftState, String> {
    Ok(state.core.analyze_draft(&draft, target_role).await)
}

#[tauri::command]
async fn preview_augment_roll(
    augment_ids: Vec<AugmentId>,
    state: State<'_, AppRuntime>,
) -> Result<(), String> {
    state.core.bus.publish(AppEvent::AugmentOptionsDetected {
        options: augment_ids,
    });
    Ok(())
}

const DEFAULT_FEEDBACK_ENDPOINT: &str = "https://getdiff.pages.dev/get";

fn is_valid_discord_webhook(url: &str) -> bool {
    url.starts_with("https://discord.com/api/webhooks/")
        || url.starts_with("https://discordapp.com/api/webhooks/")
        || url.starts_with("https://ptb.discord.com/api/webhooks/")
        || url.starts_with("https://canary.discord.com/api/webhooks/")
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct FeedbackDiagnostics {
    app_version: String,
    patch: String,
    phase: String,
    mode: &'static str,
    lcu: String,
    os: String,
}

#[tauri::command]
async fn submit_feedback(
    submission: FeedbackSubmission,
    state: State<'_, AppRuntime>,
) -> Result<(), String> {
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

    let author_name = submission
        .author
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(80).collect::<String>())
        .unwrap_or_else(|| "Anonymous".into());

    let description: String = message.chars().take(4000).collect();

    let diagnostics = if submission.include_diagnostics {
        let snap = state.core.snapshot();
        let lcu = state.lcu.status().await;
        Some(FeedbackDiagnostics {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            patch: snap.patch,
            phase: format!("{:?}", snap.phase),
            mode: if snap.mock_mode { "Mock" } else { "Live" },
            lcu: if lcu.connected {
                format!("Connected (:{})", lcu.port.unwrap_or_default())
            } else {
                "Disconnected".into()
            },
            os: format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH),
        })
    } else {
        None
    };

    let cfg = state.core.get_config().await;
    let configured_url = cfg
        .feedback_webhook_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|_| "Failed to prepare feedback request.".to_string())?;

    // Optional custom webhook configured locally by the user.
    if let Some(webhook_url) = configured_url {
        if !is_valid_discord_webhook(webhook_url) {
            return Err("Invalid Discord webhook URL (must start with https://discord.com/api/webhooks/).".into());
        }

        let mut fields = vec![serde_json::json!({
            "name": "From",
            "value": author_name,
            "inline": true
        })];

        if let Some(d) = &diagnostics {
            fields.push(serde_json::json!({
                "name": "App Version",
                "value": d.app_version,
                "inline": true
            }));
            fields.push(serde_json::json!({
                "name": "Patch",
                "value": d.patch,
                "inline": true
            }));
            fields.push(serde_json::json!({
                "name": "Phase",
                "value": d.phase,
                "inline": true
            }));
            fields.push(serde_json::json!({
                "name": "Mode",
                "value": d.mode,
                "inline": true
            }));
            fields.push(serde_json::json!({
                "name": "LCU",
                "value": d.lcu,
                "inline": true
            }));
            fields.push(serde_json::json!({
                "name": "OS",
                "value": d.os,
                "inline": true
            }));
        }

        let payload = serde_json::json!({
            "username": "diff Feedback",
            "allowed_mentions": { "parse": [] },
            "embeds": [{
                "title": label,
                "description": description,
                "color": color,
                "fields": fields,
                "footer": {
                    "text": "diff League Companion"
                }
            }]
        });

        let resp = client
            .post(webhook_url)
            .json(&payload)
            .send()
            .await
            .map_err(|_| "Failed to reach Discord. Check your connection and try again.".to_string())?;

        if !resp.status().is_success() {
            return Err(format!(
                "Discord rejected the feedback (HTTP {}).",
                resp.status().as_u16()
            ));
        }

        info!(category = label, "Submitted feedback to Discord webhook");
        return Ok(());
    }

    // Default path: the webhook URL stays on the server, never in the client binary.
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
        .map_err(|_| "Failed to reach the feedback service. Check your connection and try again.".to_string())?;

    if !resp.status().is_success() {
        return Err(match resp.status().as_u16() {
            429 => "Too many feedback submissions. Please wait a few minutes and try again.".to_string(),
            _ => "Feedback could not be delivered right now. Please try again later.".to_string(),
        });
    }

    info!(category = label, "Submitted feedback via feedback service");
    Ok(())
}

fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            get_catalog,
            refresh_catalog,
            get_cache_status,
            get_state_snapshot,
            get_tier_list,
            get_champion_build,
            get_augment_tier_list,
            import_champion_runes,
            import_champion_spells,
            import_custom_setup,
            get_user_config,
            update_user_config,
            apply_mock_scenario,
            get_lcu_status,
            list_lcu_fixtures,
            replay_lcu_fixture,
            record_lcu_fixture,
            launch_overlay,
            stop_overlay,
            send_overlay_command,
            analyze_draft,
            preview_augment_roll,
            submit_feedback,
        ])
        .events(collect_events![DiffAppEvent])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "diff_core=info,diff_league=info,diff_ipc=info,diff_app_lib=info".into()),
        )
        .init();

    let builder = specta_builder();

    #[cfg(debug_assertions)]
    {
        if let Err(err) = builder.export(Typescript::default(), "../src/bindings.ts") {
            warn!(error = %err, "Failed to export TypeScript bindings");
        }
    }

    let initial_cfg = ConfigStore::new().load();
    let local_meta: Arc<dyn MetaDataProvider> = Arc::new(LocalJsonMetaProvider::new());
    let meta_provider: Arc<dyn MetaDataProvider> = match initial_cfg.meta_server_url.as_deref() {
        Some(url) if !url.trim().is_empty() => Arc::new(RemoteApiProvider::new(url, local_meta)),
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
    let fixtures = FixtureStore::new();
    let (overlay_tx, _) = broadcast::channel::<OverlayCommand>(64);
    let latest_overlay_cmd: Arc<RwLock<Option<OverlayCommand>>> = Arc::new(RwLock::new(None));

    let runtime = AppRuntime {
        core: core.clone(),
        mock,
        hybrid,
        lcu: lcu.clone(),
        fixtures,
        overlay_tx: overlay_tx.clone(),
        overlay_child: Mutex::new(None),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(runtime)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;

            // Forward diff-core EventBus events to Tauri frontend AND push OverlayPayloads over diff-ipc
            let app_handle = app.handle().clone();
            let core_events = core.clone();
            let ipc_tx = overlay_tx.clone();
            let latest_cmd = latest_overlay_cmd.clone();
            let mut rx = core.bus.subscribe_events();
            tauri::async_runtime::spawn(async move {
                let mut detected_augments: Vec<AugmentId> = Vec::new();

                // Seed initial overlay payload
                let init_payload = core_events.build_overlay_payload(&detected_augments).await;
                *latest_cmd.write().await = Some(OverlayCommand::SyncPayload(init_payload));

                while let Ok(event) = rx.recv().await {
                    let _ = DiffAppEvent(event.clone()).emit(&app_handle);

                    match &event {
                        AppEvent::AugmentOptionsDetected { options } => {
                            detected_augments = options.clone();
                        }
                        AppEvent::PhaseChanged { phase }
                            if *phase == diff_types::AppPhase::Disconnected =>
                        {
                            detected_augments.clear();
                        }
                        _ => {}
                    }

                    let payload = core_events.build_overlay_payload(&detected_augments).await;
                    let cmd = OverlayCommand::SyncPayload(payload);
                    *latest_cmd.write().await = Some(cmd.clone());
                    let _ = ipc_tx.send(cmd);
                }
            });

            // Start Windows Named Pipe IPC server for diff-overlay
            #[cfg(windows)]
            {
                let ipc_tx_srv = overlay_tx.clone();
                let latest_srv = latest_overlay_cmd.clone();
                tauri::async_runtime::spawn(async move {
                    diff_ipc::pipe::run_overlay_ipc_server(ipc_tx_srv, latest_srv).await;
                });
            }

            // Start LCU lockfile watcher & WebSocket subscriber
            let core_lcu = core.clone();
            let lcu_handle = lcu.clone();
            tauri::async_runtime::spawn(async move {
                run_lcu_watcher(core_lcu, lcu_handle).await;
            });

            // Start Live Client Data API poller (127.0.0.1:2999)
            let core_live = core.clone();
            tauri::async_runtime::spawn(async move {
                run_live_client_poller(core_live).await;
            });

            // Warm up Data Dragon / CommunityDragon catalog in background
            let core_init = core.clone();
            tauri::async_runtime::spawn(async move {
                match core_init.initialize_catalog(false).await {
                    Ok(status) => info!(patch = %status.patch, "Catalog ready"),
                    Err(err) => warn!(error = %err, "Catalog warm-up failed"),
                }
            });

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title("diff — League Companion");
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building diff application")
        .run(|app_handle, event| {
            if matches!(
                event,
                tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
            ) {
                let runtime = app_handle.state::<AppRuntime>();
                let _ = runtime.overlay_tx.send(OverlayCommand::Shutdown);
                if let Ok(mut guard) = runtime.overlay_child.try_lock() {
                    if let Some(mut child) = guard.take() {
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_typescript_bindings() {
        specta_builder()
            .export(Typescript::default(), "../src/bindings.ts")
            .expect("Failed to export TypeScript bindings");
    }
}
