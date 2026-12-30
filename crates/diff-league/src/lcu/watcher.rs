use std::sync::Arc;
use std::time::Duration;

use diff_core::AppCore;
use diff_types::{AppEvent, AppPhase, ChampionId, GameMode, LcuStatus, UserConfig};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::RwLock;
use tokio_tungstenite::Connector;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tracing::{debug, info, warn};

use crate::lcu::client::LcuClient;
use crate::lcu::lockfile::find_lockfile;
use crate::lcu::models::{
    LcuChampSelectSession, map_champ_select_to_draft, map_gameflow_phase, map_queue_to_game_mode,
};

#[derive(Clone, Default)]
pub struct LcuHandle {
    client: Arc<RwLock<Option<LcuClient>>>,
    phase: Arc<RwLock<AppPhase>>,
}

impl LcuHandle {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn client(&self) -> Option<LcuClient> {
        self.client.read().await.clone()
    }

    pub async fn status(&self) -> LcuStatus {
        let client = self.client.read().await;
        let phase = *self.phase.read().await;
        match client.as_ref() {
            Some(c) => LcuStatus {
                connected: true,
                port: Some(c.info().port),
                lockfile_path: Some(c.info().path.display().to_string()),
                phase,
            },
            None => LcuStatus {
                connected: false,
                port: None,
                lockfile_path: None,
                phase: AppPhase::Disconnected,
            },
        }
    }

    async fn set_connected(&self, client: LcuClient) {
        *self.client.write().await = Some(client);
    }

    async fn set_disconnected(&self) {
        *self.client.write().await = None;
        *self.phase.write().await = AppPhase::Disconnected;
    }

    async fn set_phase(&self, phase: AppPhase) {
        *self.phase.write().await = phase;
    }
}

/// Immediately re-syncs LCU gameflow phase and active Champ Select session into `AppCore`.
/// Used when the user disables Mock Mode while League Client is already connected.
pub async fn resync_lcu_state(core: &Arc<AppCore>, handle: &LcuHandle) {
    if core.get_config().await.mock_mode {
        return;
    }
    let Some(client) = handle.client().await else {
        return;
    };
    if let Ok(phase_str) = client.get_gameflow_phase().await {
        let phase = map_gameflow_phase(&phase_str);
        let mut last_auto_imported = None;
        let mut cached_mode = None;
        core.bus
            .publish(AppEvent::ClientConnectionChanged { connected: true });
        sync_phase_and_draft(
            core,
            &client,
            handle,
            phase,
            &mut last_auto_imported,
            &mut cached_mode,
        )
        .await;
    }
}

/// Resilient LCU lockfile watcher + WebSocket event loop.
/// Spawn this on any Tokio runtime (e.g. `tauri::async_runtime::spawn`).
/// When `mock_mode` is enabled in `AppCore`, LCU still tracks connection status
/// without overwriting the user's active Mock scenario on the EventBus.
pub async fn run_lcu_watcher(core: Arc<AppCore>, handle: LcuHandle) {
    let mut last_auto_imported: Option<(ChampionId, GameMode)> = None;
    let mut cached_mode: Option<GameMode> = None;

    loop {
        let Some(lockfile) = find_lockfile() else {
            if handle.client().await.is_some() {
                handle.set_disconnected().await;
                last_auto_imported = None;
                cached_mode = None;
                if !core.get_config().await.mock_mode {
                    core.bus.update_state(|s| {
                        s.phase = AppPhase::Disconnected;
                        s.draft = None;
                        s.live_game = None;
                    });
                    core.bus
                        .publish(AppEvent::ClientConnectionChanged { connected: false });
                    core.bus.publish(AppEvent::PhaseChanged {
                        phase: AppPhase::Disconnected,
                    });
                }
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        };

        let client = match LcuClient::new(lockfile.clone()) {
            Ok(c) => c,
            Err(err) => {
                warn!(error = %err, "Failed to initialize LCU HTTP client");
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };

        // Verify the client is actually responsive before marking connected
        match client.get_gameflow_phase().await {
            Ok(phase_str) => {
                info!(port = lockfile.port, phase = %phase_str, "Connected to League Client (LCU)");
                handle.set_connected(client.clone()).await;
                let phase = map_gameflow_phase(&phase_str);
                handle.set_phase(phase).await;
                if !core.get_config().await.mock_mode {
                    core.bus
                        .publish(AppEvent::ClientConnectionChanged { connected: true });
                    sync_phase_and_draft(
                        &core,
                        &client,
                        &handle,
                        phase,
                        &mut last_auto_imported,
                        &mut cached_mode,
                    )
                    .await;
                }
            }
            Err(_) => {
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        }

        // Connect to LCU WAMP WebSocket for real-time events
        if let Err(err) = run_ws_loop(
            &core,
            &client,
            &handle,
            &mut last_auto_imported,
            &mut cached_mode,
        )
        .await
        {
            debug!(error = %err, "LCU WebSocket disconnected, will retry");
        }

        handle.set_disconnected().await;
        last_auto_imported = None;
        cached_mode = None;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn run_ws_loop(
    core: &Arc<AppCore>,
    client: &LcuClient,
    handle: &LcuHandle,
    last_auto_imported: &mut Option<(ChampionId, GameMode)>,
    cached_mode: &mut Option<GameMode>,
) -> Result<(), crate::LeagueError> {
    let mut request = client
        .info()
        .ws_url()
        .into_client_request()
        .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;

    let auth = HeaderValue::from_str(&client.info().basic_auth_header())
        .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;
    request.headers_mut().insert("Authorization", auth);

    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;

    let (mut ws, _) = tokio_tungstenite::connect_async_tls_with_config(
        request,
        None,
        false,
        Some(Connector::NativeTls(tls)),
    )
    .await
    .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;

    // Subscribe to Gameflow phase + Champ Select session events (WAMP opcode 5 = SUBSCRIBE)
    ws.send(Message::Text(
        r#"[5, "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase"]"#.into(),
    ))
    .await
    .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;
    ws.send(Message::Text(
        r#"[5, "OnJsonApiEvent_lol-champ-select_v1_session"]"#.into(),
    ))
    .await
    .map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;

    while let Some(msg) = ws.next().await {
        let msg = msg.map_err(|e| crate::LeagueError::WebSocket(e.to_string()))?;
        let Message::Text(text) = msg else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let Ok(arr) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(event_name) = arr.get(1).and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(payload) = arr.get(2) else {
            continue;
        };

        if event_name == "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase" {
            if let Some(phase_str) = payload.get("data").and_then(|v| v.as_str()) {
                let phase = map_gameflow_phase(phase_str);
                handle.set_phase(phase).await;
                if !core.get_config().await.mock_mode {
                    sync_phase_and_draft(
                        core,
                        client,
                        handle,
                        phase,
                        last_auto_imported,
                        cached_mode,
                    )
                    .await;
                }
            }
        } else if event_name == "OnJsonApiEvent_lol-champ-select_v1_session" {
            if core.get_config().await.mock_mode {
                continue;
            }
            if payload.get("eventType").and_then(|v| v.as_str()) == Some("Delete") {
                *cached_mode = None;
                *last_auto_imported = None;
                core.bus.update_state(|s| {
                    s.draft = None;
                });
                if let Ok(phase_str) = client.get_gameflow_phase().await {
                    let phase = map_gameflow_phase(&phase_str);
                    handle.set_phase(phase).await;
                    if phase != AppPhase::ChampSelect {
                        core.bus.update_state(|s| {
                            s.phase = phase;
                            s.draft = None;
                        });
                        core.bus.publish(AppEvent::PhaseChanged { phase });
                    }
                }
                continue;
            }
            if let Some(data) = payload.get("data")
                && let Ok(session) = serde_json::from_value::<LcuChampSelectSession>(data.clone())
            {
                if session.my_team.is_empty() && session.their_team.is_empty() {
                    continue;
                }
                let mode = match *cached_mode {
                    Some(m) => m,
                    None => {
                        let resolved = resolve_game_mode(client).await;
                        *cached_mode = Some(resolved);
                        resolved
                    }
                };
                publish_draft_and_auto_import(core, session, mode, last_auto_imported).await;
            }
        }
    }

    Ok(())
}

async fn resolve_game_mode(client: &LcuClient) -> GameMode {
    match client.get_gameflow_session().await {
        Ok(session) => map_queue_to_game_mode(
            session.game_data.queue.id,
            &session.game_data.queue.game_mode,
            &session.game_data.queue.name,
        ),
        Err(_) => GameMode::RankedSolo,
    }
}

async fn sync_phase_and_draft(
    core: &Arc<AppCore>,
    client: &LcuClient,
    handle: &LcuHandle,
    phase: AppPhase,
    last_auto_imported: &mut Option<(ChampionId, GameMode)>,
    cached_mode: &mut Option<GameMode>,
) {
    handle.set_phase(phase).await;
    if phase != AppPhase::ChampSelect {
        *last_auto_imported = None;
        *cached_mode = None;
    }

    core.bus.update_state(|s| {
        s.phase = phase;
        if phase != AppPhase::ChampSelect {
            s.draft = None;
        }
        if phase != AppPhase::InGame {
            s.live_game = None;
        }
    });
    core.bus.publish(AppEvent::PhaseChanged { phase });

    if phase == AppPhase::ChampSelect {
        let mode = resolve_game_mode(client).await;
        *cached_mode = Some(mode);
        let session = match client.get_champ_select_session().await {
            Ok(s) => Some(s),
            Err(_) => {
                // Brief retry in case LCU emitted gameflow-phase before champ-select session initialized
                tokio::time::sleep(Duration::from_millis(250)).await;
                client.get_champ_select_session().await.ok()
            }
        };
        if let Some(session) = session
            && (!session.my_team.is_empty() || !session.their_team.is_empty())
        {
            publish_draft_and_auto_import(core, session, mode, last_auto_imported).await;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoImportAction {
    FullBuild,
    RunesAndSpells,
    None,
}

fn auto_import_action(mode: GameMode, cfg: &UserConfig) -> AutoImportAction {
    if mode == GameMode::AramMayhem && cfg.auto_import_build {
        return AutoImportAction::FullBuild;
    }
    if cfg.auto_import_runes || cfg.auto_import_spells {
        AutoImportAction::RunesAndSpells
    } else {
        AutoImportAction::None
    }
}

async fn publish_draft_and_auto_import(
    core: &Arc<AppCore>,
    session: LcuChampSelectSession,
    mode: GameMode,
    last_auto_imported: &mut Option<(ChampionId, GameMode)>,
) {
    let draft = map_champ_select_to_draft(&session, mode);
    let local_slot = draft.allies.iter().find(|s| s.is_local_player).cloned();

    core.bus.update_state(|s| {
        s.phase = AppPhase::ChampSelect;
        s.draft = Some(draft.clone());
    });
    core.bus.publish(AppEvent::DraftUpdated(draft));

    // Auto-import once when local player locks in / receives a champion
    if let Some(slot) = local_slot
        && let Some(champ_id) = slot.champion_id
        && slot.completed
        && *last_auto_imported != Some((champ_id, mode))
    {
        *last_auto_imported = Some((champ_id, mode));
        let cfg = core.get_config().await;
        match auto_import_action(mode, &cfg) {
            AutoImportAction::FullBuild => {
                if let Err(err) = core
                    .import_champion_build(champ_id, mode, slot.assigned_role, None)
                    .await
                {
                    warn!(error = %err, "Auto-import ARAM Mayhem build failed; falling back to runes/spells");
                    if let Err(err) = core
                        .import_champion_runes(champ_id, mode, slot.assigned_role)
                        .await
                    {
                        warn!(error = %err, "Auto-import runes failed");
                    }
                    if let Err(err) = core
                        .import_champion_spells(champ_id, mode, slot.assigned_role)
                        .await
                    {
                        warn!(error = %err, "Auto-import spells failed");
                    }
                }
            }
            AutoImportAction::RunesAndSpells => {
                if cfg.auto_import_runes
                    && let Err(err) = core
                        .import_champion_runes(champ_id, mode, slot.assigned_role)
                        .await
                {
                    warn!(error = %err, "Auto-import runes failed");
                }
                if cfg.auto_import_spells
                    && let Err(err) = core
                        .import_champion_spells(champ_id, mode, slot.assigned_role)
                        .await
                {
                    warn!(error = %err, "Auto-import spells failed");
                }
            }
            AutoImportAction::None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aram_mayhem_auto_imports_full_build_when_enabled() {
        let cfg = UserConfig::default();
        assert!(cfg.auto_import_build);
        assert_eq!(
            auto_import_action(GameMode::AramMayhem, &cfg),
            AutoImportAction::FullBuild
        );
        assert_eq!(
            auto_import_action(GameMode::RankedSolo, &cfg),
            AutoImportAction::RunesAndSpells
        );
    }

    #[test]
    fn disabling_auto_build_falls_back_to_legacy_toggles() {
        let cfg = UserConfig {
            auto_import_build: false,
            ..Default::default()
        };
        assert_eq!(
            auto_import_action(GameMode::AramMayhem, &cfg),
            AutoImportAction::RunesAndSpells
        );
        let cfg = UserConfig {
            auto_import_build: false,
            auto_import_runes: false,
            auto_import_spells: false,
            ..Default::default()
        };
        assert_eq!(
            auto_import_action(GameMode::AramMayhem, &cfg),
            AutoImportAction::None
        );
    }
}
