//! Versioned UI <-> `diff-service` IPC protocol over Windows Named Pipes.
//!
//! Design goals (PLAN-GPUI.md Stage 3):
//! - Separate channel (`\\.\pipe\diff-ui-ipc-v1`) from the overlay channel (`\\.\pipe\diff-ipc-v1`).
//! - Explicit protocol versioning (`UI_PROTOCOL_VERSION`) checked during `Hello` / `Welcome`.
//! - Snapshot-on-connect (`Welcome` delivers current state, config, LCU status, overlay status,
//!   and saved navigation state), followed strictly by incremental `UiEvent` deltas.
//! - Static catalog fetched on demand (`GetCatalog`) so `diff-service` holds a single catalog
//!   in `AppCore` without duplicating it per client connection.

use diff_types::{
    AppEvent, AugmentRecommendation, CacheStatus, ChampionBuild, ChampionId, DraftState,
    FeedbackSubmission, FixtureSummary, GameMode, ItemId, LcuStatus, MockScenario, Role,
    RunePageSetup, StateSnapshot, StaticCatalog, SummonerSpellId, TierListEntry, TierListFilter,
    UserConfig,
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::IpcError;

pub const DEFAULT_UI_PIPE_NAME: &str = r"\\.\pipe\diff-ui-ipc-v1";
pub const UI_PROTOCOL_VERSION: u32 = 1;
/// Generous frame ceiling for on-demand `GetCatalog` responses (~4–8 MiB JSON).
pub const MAX_UI_FRAME_BYTES: usize = 32 * 1024 * 1024;

/// Compact workspace navigation state persisted by `diff-service` across UI restarts
/// (including automatic close on `InGame` and reopen after match end).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedNavState {
    pub tab: String,
    pub champion_id: Option<ChampionId>,
    pub role: Option<Role>,
    pub mode: GameMode,
}

impl Default for SavedNavState {
    fn default() -> Self {
        Self {
            tab: "tierlist".into(),
            champion_id: Some(ChampionId(103)),
            role: Some(Role::Mid),
            mode: GameMode::RankedSolo,
        }
    }
}

/// Top-level framed message on the UI IPC channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
pub enum UiWireMessage {
    Hello {
        protocol_version: u32,
        client_pid: u32,
    },
    Welcome {
        protocol_version: u32,
        service_pid: u32,
        snapshot: Box<StateSnapshot>,
        config: Box<UserConfig>,
        lcu_status: LcuStatus,
        overlay_running: bool,
        overlay_click_through: bool,
        saved_nav: Option<SavedNavState>,
    },
    ProtocolMismatch {
        server_version: u32,
        client_version: u32,
        message: String,
    },
    Request {
        id: u64,
        request: UiRequest,
    },
    Response {
        id: u64,
        result: Result<UiResponse, String>,
    },
    Event(UiEvent),
    Ping {
        seq: u64,
    },
    Pong {
        seq: u64,
    },
}

/// Commands sent from `diff-desktop` (or tray/CLI helpers) to `diff-service`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "args", rename_all = "camelCase")]
pub enum UiRequest {
    InitializeCatalog {
        force: bool,
    },
    GetCatalog,
    GetCacheStatus,
    GetTierList(TierListFilter),
    GetChampionBuild {
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    },
    GetAugmentTierList {
        champion_id: Option<ChampionId>,
    },
    AnalyzeDraft {
        draft: DraftState,
        target_role: Option<Role>,
    },
    ImportChampionRunes {
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    },
    ImportChampionSpells {
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
    },
    ImportCustomSetup {
        champion_id: ChampionId,
        runes: RunePageSetup,
        spells: Option<[SummonerSpellId; 2]>,
        #[serde(default)]
        mode: Option<GameMode>,
        #[serde(default)]
        role: Option<Role>,
        #[serde(default)]
        core_items: Option<Vec<ItemId>>,
    },
    ChampSelectAction {
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    },
    BenchSwap {
        champion_id: ChampionId,
    },
    ImportChampionBuild {
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        core_items: Option<Vec<ItemId>>,
    },
    GetUserConfig,
    UpdateUserConfig(UserConfig),
    GetStateSnapshot,
    GetLcuStatus,
    ListFixtures,
    ReplayFixture {
        id: String,
    },
    RecordFixture {
        name: Option<String>,
    },
    ApplyMockScenario(MockScenario),
    LaunchOverlay,
    StopOverlay,
    ToggleOverlayClickThrough,
    SubmitFeedback(FeedbackSubmission),
    SaveNavState(SavedNavState),
    GetSavedNavState,
    OpenUiWindow,
    ShutdownService,
}

/// Typed responses returned by `diff-service` for each `UiRequest`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "res", content = "data", rename_all = "camelCase")]
pub enum UiResponse {
    Ack,
    CacheStatus(CacheStatus),
    Catalog(Box<StaticCatalog>),
    TierList(Vec<TierListEntry>),
    ChampionBuild(Box<ChampionBuild>),
    AugmentTierList(Vec<AugmentRecommendation>),
    Draft(Box<DraftState>),
    Message(String),
    UserConfig(UserConfig),
    StateSnapshot(Box<StateSnapshot>),
    LcuStatus(LcuStatus),
    Fixtures(Vec<FixtureSummary>),
    Bool(bool),
    SavedNavState(Option<SavedNavState>),
}

/// Incremental server-pushed events delivered to connected UI clients after `Welcome`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum UiEvent {
    App(AppEvent),
    ConfigUpdated(UserConfig),
    OverlayStatus {
        running: bool,
        click_through: bool,
    },
    /// Sent when `config.close_ui_in_game` is enabled and the match enters `InGame`.
    CloseUiForGame,
    /// Sent when an existing desktop window should be restored and brought to the foreground
    /// instead of spawning a duplicate process.
    FocusWindow,
    /// Sent when the user clicks "Exit" in the system tray or requests full shutdown.
    ServiceShuttingDown,
}

/// Write a length-prefixed JSON UI frame (4-byte big-endian length header + UTF-8 JSON payload).
pub async fn write_ui_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &UiWireMessage,
) -> Result<(), IpcError> {
    let payload = serde_json::to_vec(message)?;
    if payload.len() > MAX_UI_FRAME_BYTES {
        return Err(IpcError::FrameTooLarge(payload.len()));
    }
    let len = payload.len() as u32;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

/// Read a length-prefixed JSON UI frame. Returns `Ok(None)` on clean EOF.
pub async fn read_ui_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<UiWireMessage>, IpcError> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(IpcError::Io(err)),
    }

    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_UI_FRAME_BYTES {
        return Err(IpcError::FrameTooLarge(len));
    }

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    let message = serde_json::from_slice(&payload)?;
    Ok(Some(message))
}

#[cfg(windows)]
pub mod ui_pipe {
    use tokio::net::windows::named_pipe::{
        ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
    };

    use super::DEFAULT_UI_PIPE_NAME;
    use crate::IpcError;

    pub fn create_ui_server(
        pipe_name: Option<&str>,
        first_instance: bool,
    ) -> Result<NamedPipeServer, IpcError> {
        let name = pipe_name.unwrap_or(DEFAULT_UI_PIPE_NAME);
        let server = ServerOptions::new()
            .first_pipe_instance(first_instance)
            .in_buffer_size(256 * 1024)
            .out_buffer_size(256 * 1024)
            .create(name)?;
        Ok(server)
    }

    pub fn connect_ui_client(pipe_name: Option<&str>) -> Result<NamedPipeClient, IpcError> {
        let name = pipe_name.unwrap_or(DEFAULT_UI_PIPE_NAME);
        let client = ClientOptions::new().open(name)?;
        Ok(client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::AppPhase;

    #[tokio::test]
    async fn roundtrip_ui_wire_messages() {
        let (mut tx, mut rx) = tokio::io::duplex(16 * 1024);

        let hello = UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 4242,
        };
        write_ui_frame(&mut tx, &hello).await.expect("write hello");
        let got = read_ui_frame(&mut rx)
            .await
            .expect("read hello")
            .expect("some");
        assert!(matches!(
            got,
            UiWireMessage::Hello {
                protocol_version: UI_PROTOCOL_VERSION,
                client_pid: 4242
            }
        ));

        let nav = SavedNavState {
            tab: "champion".into(),
            champion_id: Some(ChampionId(103)),
            role: Some(Role::Mid),
            mode: GameMode::RankedSolo,
        };
        let req = UiWireMessage::Request {
            id: 7,
            request: UiRequest::SaveNavState(nav.clone()),
        };
        write_ui_frame(&mut tx, &req).await.expect("write req");
        let got_req = read_ui_frame(&mut rx)
            .await
            .expect("read req")
            .expect("some");
        match got_req {
            UiWireMessage::Request {
                id: 7,
                request: UiRequest::SaveNavState(saved),
            } => assert_eq!(saved, nav),
            other => panic!("unexpected: {other:?}"),
        }

        let ev = UiWireMessage::Event(UiEvent::App(AppEvent::PhaseChanged {
            phase: AppPhase::InGame,
        }));
        write_ui_frame(&mut tx, &ev).await.expect("write ev");
        let got_ev = read_ui_frame(&mut rx)
            .await
            .expect("read ev")
            .expect("some");
        assert!(matches!(
            got_ev,
            UiWireMessage::Event(UiEvent::App(AppEvent::PhaseChanged {
                phase: AppPhase::InGame
            }))
        ));

        let focus_ev = UiWireMessage::Event(UiEvent::FocusWindow);
        write_ui_frame(&mut tx, &focus_ev)
            .await
            .expect("write focus");
        let got_focus = read_ui_frame(&mut rx)
            .await
            .expect("read focus")
            .expect("some");
        assert!(matches!(
            got_focus,
            UiWireMessage::Event(UiEvent::FocusWindow)
        ));

        let cs_req = UiWireMessage::Request {
            id: 8,
            request: UiRequest::ChampSelectAction {
                action_id: 14,
                champion_id: ChampionId(103),
                complete: true,
            },
        };
        write_ui_frame(&mut tx, &cs_req).await.expect("write cs");
        assert!(matches!(
            read_ui_frame(&mut rx).await.unwrap().unwrap(),
            UiWireMessage::Request {
                id: 8,
                request: UiRequest::ChampSelectAction {
                    action_id: 14,
                    champion_id: ChampionId(103),
                    complete: true
                }
            }
        ));

        let bench_req = UiWireMessage::Request {
            id: 9,
            request: UiRequest::BenchSwap {
                champion_id: ChampionId(222),
            },
        };
        write_ui_frame(&mut tx, &bench_req)
            .await
            .expect("write bench");
        assert!(matches!(
            read_ui_frame(&mut rx).await.unwrap().unwrap(),
            UiWireMessage::Request {
                id: 9,
                request: UiRequest::BenchSwap {
                    champion_id: ChampionId(222)
                }
            }
        ));

        // Legacy ImportCustomSetup JSON without optional mode/role/core_items must still deserialize
        let legacy_json = r#"{"op":"importCustomSetup","args":{"champion_id":103,"runes":{"name":"Ahri","primaryStyleId":8100,"subStyleId":8200,"selectedPerkIds":[8112]},"spells":[4,14]}}"#;
        let parsed: UiRequest = serde_json::from_str(legacy_json).expect("legacy import");
        assert!(matches!(
            parsed,
            UiRequest::ImportCustomSetup {
                champion_id: ChampionId(103),
                mode: None,
                role: None,
                core_items: None,
                ..
            }
        ));
    }

    #[tokio::test]
    async fn rejects_oversized_and_truncated_ui_frames() {
        // 1. Oversized length prefix must fail before allocation
        let (mut tx, mut rx) = tokio::io::duplex(64);
        let too_large = (MAX_UI_FRAME_BYTES as u32) + 1;
        tx.write_all(&too_large.to_be_bytes()).await.unwrap();
        tx.flush().await.unwrap();

        let err = read_ui_frame(&mut rx)
            .await
            .expect_err("expected FrameTooLarge");
        assert!(matches!(err, IpcError::FrameTooLarge(n) if n == MAX_UI_FRAME_BYTES + 1));

        // 2. Clean EOF on frame boundary returns Ok(None)
        let (tx_eof, mut rx_eof) = tokio::io::duplex(64);
        drop(tx_eof);
        assert!(read_ui_frame(&mut rx_eof).await.unwrap().is_none());

        // 3. Truncated body returns an I/O error
        let (mut tx_trunc, mut rx_trunc) = tokio::io::duplex(64);
        tx_trunc.write_all(&10u32.to_be_bytes()).await.unwrap();
        tx_trunc.write_all(b"{\"a\":").await.unwrap();
        drop(tx_trunc);
        assert!(matches!(
            read_ui_frame(&mut rx_trunc).await,
            Err(IpcError::Io(_))
        ));
    }
}
