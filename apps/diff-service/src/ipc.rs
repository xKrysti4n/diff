use std::sync::Arc;
use std::sync::atomic::Ordering;

use diff_ipc::{
    UI_PROTOCOL_VERSION, UiEvent, UiRequest, UiResponse, UiWireMessage, read_ui_frame,
    write_ui_frame,
};
use diff_types::{FeedbackSubmission, UserConfig};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{broadcast, watch};
use tracing::{debug, info, warn};

use crate::{ServiceState, UiClientGuard};

impl ServiceState {
    pub async fn build_welcome(&self) -> UiWireMessage {
        UiWireMessage::Welcome {
            protocol_version: UI_PROTOCOL_VERSION,
            service_pid: std::process::id(),
            snapshot: Box::new(self.core.snapshot()),
            config: Box::new(self.core.get_config().await),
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
                mode,
                role,
                core_items,
            } => self
                .core
                .import_custom_setup(champion_id, runes, spells, mode, role, core_items)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::ChampSelectAction {
                action_id,
                champion_id,
                complete,
            } => self
                .core
                .champ_select_action(action_id, champion_id, complete)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::BenchSwap { champion_id } => self
                .core
                .bench_swap(champion_id)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::ImportChampionBuild {
                champion_id,
                mode,
                role,
                core_items,
            } => self
                .core
                .import_champion_build(champion_id, mode, role, core_items)
                .await
                .map(UiResponse::Message)
                .map_err(|e| e.to_string()),
            UiRequest::GetUserConfig => Ok(UiResponse::UserConfig(self.core.get_config().await)),
            UiRequest::UpdateUserConfig(cfg) => {
                let was_mock = self.core.get_config().await.mock_mode;
                self.hybrid.set_mock_mode(cfg.mock_mode);
                let saved: UserConfig = self
                    .core
                    .update_config(cfg)
                    .await
                    .map_err(|e| e.to_string())?;
                let _ = self.ui_event_tx.send(UiEvent::ConfigUpdated(saved.clone()));
                if was_mock && !saved.mock_mode {
                    diff_league::resync_lcu_state(&self.core, &self.lcu).await;
                }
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
        let cfg = self.core.get_config().await;
        let snap = self.core.snapshot();
        diff_core::feedback::submit_feedback(
            &self.http_client,
            &cfg,
            &snap,
            env!("CARGO_PKG_VERSION"),
            "GPUI/service",
            submission,
        )
        .await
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
