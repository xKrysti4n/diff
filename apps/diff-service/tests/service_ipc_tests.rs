//! Stage 3 integration tests for `diff-service` and the versioned UI IPC channel:
//! 1. Versioned handshake (`Hello` / `Welcome`) and protocol mismatch rejection.
//! 2. Saved navigation state across UI disconnect & reconnect (restart UI during match).
//! 3. In-game mode (`close_ui_in_game = true`): `CloseUiForGame` on `InGame`, auto-reopen
//!    on match end (`Disconnected`), and cancellation of auto-reopen if opened manually from tray.
//! 4. Single-instance guard prevents duplicate `diff-service` processes.
//! 5. Tray exit / `ShutdownService` broadcasts `ServiceShuttingDown` and cleanly stops the IPC server.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use diff_ipc::{
    SavedNavState, UI_PROTOCOL_VERSION, UiEvent, UiRequest, UiResponse, UiWireMessage,
    read_ui_frame, write_ui_frame,
};
use diff_service::instance::SingleInstanceGuard;
use diff_service::{ServiceState, serve_ui_connection};
use diff_types::{ChampionId, GameMode, MockScenario, Role};
use tokio::sync::watch;

fn make_test_service() -> (Arc<ServiceState>, Arc<AtomicUsize>, watch::Receiver<bool>) {
    let reopen_count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&reopen_count);
    let launcher = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let state = ServiceState::for_testing(launcher, shutdown_tx);
    state.spawn_event_bridge();
    (state, reopen_count, shutdown_rx)
}

#[tokio::test]
async fn stage3_handshake_rejects_mismatched_protocol_version() {
    let (state, _, _) = make_test_service();
    let (mut client, server) = tokio::io::duplex(64 * 1024);
    let srv = tokio::spawn(serve_ui_connection(server, Arc::clone(&state)));

    write_ui_frame(
        &mut client,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION + 99,
            client_pid: 1234,
        },
    )
    .await
    .expect("write bad hello");

    let reply = read_ui_frame(&mut client)
        .await
        .expect("read reply")
        .expect("frame");
    assert!(matches!(
        reply,
        UiWireMessage::ProtocolMismatch {
            server_version: UI_PROTOCOL_VERSION,
            ..
        }
    ));
    let _ = srv.await;
}

#[tokio::test]
async fn stage3_nav_state_persists_across_ui_restart_during_match() {
    let (state, _, _) = make_test_service();

    // First UI connection: handshake, save nav state, disconnect
    {
        let (mut client, server) = tokio::io::duplex(64 * 1024);
        let srv = tokio::spawn(serve_ui_connection(server, Arc::clone(&state)));

        write_ui_frame(
            &mut client,
            &UiWireMessage::Hello {
                protocol_version: UI_PROTOCOL_VERSION,
                client_pid: 1001,
            },
        )
        .await
        .unwrap();
        let welcome = read_ui_frame(&mut client).await.unwrap().unwrap();
        assert!(matches!(
            welcome,
            UiWireMessage::Welcome {
                saved_nav: None,
                ..
            }
        ));

        let nav = SavedNavState {
            tab: "champion".into(),
            champion_id: Some(ChampionId(103)),
            role: Some(Role::Mid),
            mode: GameMode::RankedSolo,
        };
        write_ui_frame(
            &mut client,
            &UiWireMessage::Request {
                id: 1,
                request: UiRequest::SaveNavState(nav.clone()),
            },
        )
        .await
        .unwrap();

        let resp = read_ui_frame(&mut client).await.unwrap().unwrap();
        assert!(matches!(
            resp,
            UiWireMessage::Response {
                id: 1,
                result: Ok(UiResponse::Ack)
            }
        ));

        drop(client);
        let _ = srv.await;
    }

    // Second UI connection (simulating UI reopen from tray during match): receives saved nav in Welcome
    {
        let (mut client, server) = tokio::io::duplex(64 * 1024);
        let srv = tokio::spawn(serve_ui_connection(server, Arc::clone(&state)));

        write_ui_frame(
            &mut client,
            &UiWireMessage::Hello {
                protocol_version: UI_PROTOCOL_VERSION,
                client_pid: 1002,
            },
        )
        .await
        .unwrap();
        let welcome = read_ui_frame(&mut client).await.unwrap().unwrap();
        match welcome {
            UiWireMessage::Welcome {
                saved_nav: Some(nav),
                ..
            } => {
                assert_eq!(nav.tab, "champion");
                assert_eq!(nav.champion_id, Some(ChampionId(103)));
                assert_eq!(nav.role, Some(Role::Mid));
            }
            other => panic!("expected Welcome with saved_nav, got {other:?}"),
        }

        drop(client);
        let _ = srv.await;
    }
}

#[tokio::test]
async fn stage3_close_ui_in_game_and_auto_reopen_after_match() {
    let (state, reopen_count, _) = make_test_service();
    let mut ui_rx = state.ui_event_tx.subscribe();

    // Enable close_ui_in_game via IPC handler
    let mut cfg = state.core.get_config().await;
    cfg.close_ui_in_game = true;
    state
        .handle_request(UiRequest::UpdateUserConfig(cfg))
        .await
        .expect("update config");

    // Transition into InGame via mock scenario
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::AramMayhemInGame))
        .await
        .expect("apply in-game scenario");

    // Expect UiEvent::CloseUiForGame to be broadcast
    let mut saw_close_ui = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        if let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(200), ui_rx.recv()).await
            && matches!(ev, UiEvent::CloseUiForGame)
        {
            saw_close_ui = true;
            break;
        }
    }
    assert!(
        saw_close_ui,
        "Expected CloseUiForGame event when entering InGame"
    );
    assert_eq!(reopen_count.load(Ordering::SeqCst), 0);

    // Match ends -> transition to Disconnected -> diff-service automatically reopens UI
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::Disconnected))
        .await
        .expect("disconnect");

    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        reopen_count.load(Ordering::SeqCst),
        1,
        "Expected diff-service to auto-reopen UI after match ends"
    );
}

#[test]
fn stage3_single_instance_guard_prevents_duplicates() {
    let unique_name = format!(
        "Local\\diff-service-test-mutex-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );

    let first = SingleInstanceGuard::try_acquire(&unique_name)
        .expect("acquire 1")
        .expect("first owner should succeed");

    let second = SingleInstanceGuard::try_acquire(&unique_name).expect("acquire 2");
    assert!(
        second.is_none(),
        "second instance must be rejected while first holds the mutex"
    );

    drop(first);

    let third = SingleInstanceGuard::try_acquire(&unique_name).expect("acquire 3");
    assert!(
        third.is_some(),
        "mutex must be acquirable again after first instance exits"
    );
}

#[tokio::test]
async fn stage3_ipc_import_champion_build_returns_message() {
    let (state, _, _) = make_test_service();
    let response = state
        .handle_request(UiRequest::ImportChampionBuild {
            champion_id: ChampionId(222),
            mode: GameMode::AramMayhem,
            role: None,
            core_items: None,
        })
        .await
        .expect("import build request");
    match response {
        UiResponse::Message(message) => {
            assert!(
                message.contains("Imported"),
                "unexpected message: {message}"
            );
            assert!(
                message.contains("item set"),
                "unexpected message: {message}"
            );
        }
        other => panic!("expected Message response, got {other:?}"),
    }
}

#[tokio::test]
async fn stage3_tray_shutdown_notifies_ui_and_stops_service() {
    let (state, _, shutdown_rx) = make_test_service();
    let (mut client, server) = tokio::io::duplex(64 * 1024);
    let srv = tokio::spawn(serve_ui_connection(server, Arc::clone(&state)));

    write_ui_frame(
        &mut client,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 2026,
        },
    )
    .await
    .unwrap();
    let _ = read_ui_frame(&mut client).await.unwrap().unwrap();

    // Request shutdown (equivalent to clicking "Exit diff" in system tray)
    write_ui_frame(
        &mut client,
        &UiWireMessage::Request {
            id: 99,
            request: UiRequest::ShutdownService,
        },
    )
    .await
    .unwrap();

    let mut saw_shutdown_ev = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(200), read_ui_frame(&mut client)).await {
            Ok(Ok(Some(UiWireMessage::Event(UiEvent::ServiceShuttingDown)))) => {
                saw_shutdown_ev = true;
                break;
            }
            Ok(Ok(Some(_))) => continue,
            _ => break,
        }
    }

    assert!(
        saw_shutdown_ev,
        "Expected ServiceShuttingDown event on tray exit"
    );
    assert!(
        *shutdown_rx.borrow(),
        "Expected shutdown watch signal to be true"
    );
    drop(client);
    let _ = srv.await;
}

#[cfg(windows)]
#[tokio::test]
async fn stage3_named_pipe_reconnect_after_service_restart() {
    let pipe_name = format!(r"\\.\pipe\diff-ui-test-reconnect-{}", std::process::id());

    // Start service #1 on unique named pipe
    let (state1, _, rx1) = make_test_service();
    let srv1 = tokio::spawn(diff_service::run_ui_ipc_server(
        Some(pipe_name.clone()),
        Arc::clone(&state1),
        rx1,
    ));
    tokio::time::sleep(Duration::from_millis(80)).await;

    // Connect client #1, verify Welcome
    let mut c1 = diff_ipc::ui_pipe::connect_ui_client(Some(&pipe_name)).expect("connect 1");
    write_ui_frame(
        &mut c1,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 3001,
        },
    )
    .await
    .unwrap();
    let w1 = read_ui_frame(&mut c1).await.unwrap().unwrap();
    assert!(matches!(w1, UiWireMessage::Welcome { .. }));

    // Shut down service #1 (simulating connection loss / service restart)
    state1.request_shutdown().await;
    drop(c1);
    let _ = tokio::time::timeout(Duration::from_secs(2), srv1).await;

    // Start service #2 on the SAME pipe name and verify client can reconnect cleanly
    let (state2, _, rx2) = make_test_service();
    let srv2 = tokio::spawn(diff_service::run_ui_ipc_server(
        Some(pipe_name.clone()),
        Arc::clone(&state2),
        rx2,
    ));

    let mut c2 = None;
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if let Ok(cli) = diff_ipc::ui_pipe::connect_ui_client(Some(&pipe_name)) {
            c2 = Some(cli);
            break;
        }
    }
    let mut c2 = c2.expect("reconnect 2");
    write_ui_frame(
        &mut c2,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 3001,
        },
    )
    .await
    .unwrap();
    let w2 = read_ui_frame(&mut c2).await.unwrap().unwrap();
    assert!(matches!(w2, UiWireMessage::Welcome { .. }));

    state2.request_shutdown().await;
    drop(c2);
    let _ = tokio::time::timeout(Duration::from_secs(2), srv2).await;
}

#[tokio::test]
async fn open_ui_window_focuses_connected_client_instead_of_spawning_duplicate() {
    let (state, reopen_count, _) = make_test_service();
    let (mut client, server) = tokio::io::duplex(64 * 1024);
    let srv = tokio::spawn(serve_ui_connection(server, Arc::clone(&state)));

    write_ui_frame(
        &mut client,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 4001,
        },
    )
    .await
    .unwrap();
    let _ = read_ui_frame(&mut client).await.unwrap().unwrap();
    assert_eq!(state.connected_ui_clients(), 1);

    // Tray "Open diff" or second desktop launch requests OpenUiWindow
    state.open_ui_window().expect("open_ui_window");
    assert_eq!(
        reopen_count.load(Ordering::SeqCst),
        0,
        "must not spawn a duplicate desktop process while a client is connected"
    );

    let frame = tokio::time::timeout(Duration::from_secs(2), read_ui_frame(&mut client))
        .await
        .expect("timeout")
        .expect("read")
        .expect("frame");
    assert!(matches!(frame, UiWireMessage::Event(UiEvent::FocusWindow)));

    drop(client);
    let _ = srv.await;
    assert_eq!(state.connected_ui_clients(), 0);
}

#[tokio::test]
async fn manual_restore_during_in_game_prevents_post_match_duplicate_spawn() {
    let (state, reopen_count, _) = make_test_service();

    // Connect UI #1 and enable close_ui_in_game
    let (mut client1, server1) = tokio::io::duplex(64 * 1024);
    let srv1 = tokio::spawn(serve_ui_connection(server1, Arc::clone(&state)));
    write_ui_frame(
        &mut client1,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 5001,
        },
    )
    .await
    .unwrap();
    let _ = read_ui_frame(&mut client1).await.unwrap().unwrap();

    let mut cfg = state.core.get_config().await;
    cfg.close_ui_in_game = true;
    state
        .handle_request(UiRequest::UpdateUserConfig(cfg))
        .await
        .unwrap();

    // Enter InGame -> service sends CloseUiForGame, UI #1 closes
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::AramMayhemInGame))
        .await
        .unwrap();
    let mut saw_close = false;
    for _ in 0..8 {
        if let Ok(Ok(Some(UiWireMessage::Event(UiEvent::CloseUiForGame)))) =
            tokio::time::timeout(Duration::from_millis(250), read_ui_frame(&mut client1)).await
        {
            saw_close = true;
            break;
        }
    }
    assert!(saw_close, "expected CloseUiForGame");
    drop(client1);
    let _ = srv1.await;
    assert_eq!(state.connected_ui_clients(), 0);

    // User manually launches desktop UI directly during the match (UI #2 connects)
    let (mut client2, server2) = tokio::io::duplex(64 * 1024);
    let srv2 = tokio::spawn(serve_ui_connection(server2, Arc::clone(&state)));
    write_ui_frame(
        &mut client2,
        &UiWireMessage::Hello {
            protocol_version: UI_PROTOCOL_VERSION,
            client_pid: 5002,
        },
    )
    .await
    .unwrap();
    let _ = read_ui_frame(&mut client2).await.unwrap().unwrap();
    assert_eq!(state.connected_ui_clients(), 1);

    // Match ends -> must NOT spawn a duplicate desktop window
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::Disconnected))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(
        reopen_count.load(Ordering::SeqCst),
        0,
        "must not spawn a duplicate window when UI was manually restored during match"
    );

    drop(client2);
    let _ = srv2.await;
}

#[tokio::test]
async fn close_ui_in_game_does_not_reopen_if_no_ui_was_connected() {
    let (state, reopen_count, _) = make_test_service();
    let mut cfg = state.core.get_config().await;
    cfg.close_ui_in_game = true;
    state
        .handle_request(UiRequest::UpdateUserConfig(cfg))
        .await
        .unwrap();

    // Enter InGame and leave without any UI connected
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::AramMayhemInGame))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(80)).await;
    state
        .handle_request(UiRequest::ApplyMockScenario(MockScenario::Disconnected))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert_eq!(
        reopen_count.load(Ordering::SeqCst),
        0,
        "must not auto-open a UI window that was never automatically closed"
    );
}

#[tokio::test]
async fn spawn_event_bridge_is_idempotent() {
    let (state, _, _) = make_test_service();
    // make_test_service already called spawn_event_bridge once
    assert!(
        !state.spawn_event_bridge(),
        "second spawn_event_bridge call must be a no-op"
    );
}

#[tokio::test]
async fn draft_end_to_end_ipc_actions_and_full_setup_sync() {
    let (state, _, _) = make_test_service();

    // Hover & lock-in champ select action
    let hover = state
        .handle_request(UiRequest::ChampSelectAction {
            action_id: 5,
            champion_id: ChampionId(103),
            complete: false,
        })
        .await
        .expect("hover action");
    assert!(matches!(hover, UiResponse::Message(m) if m.contains("Hovered")));

    let lock = state
        .handle_request(UiRequest::ChampSelectAction {
            action_id: 5,
            champion_id: ChampionId(103),
            complete: true,
        })
        .await
        .expect("lock action");
    assert!(matches!(lock, UiResponse::Message(m) if m.contains("Confirmed")));

    // ARAM bench swap
    let swap = state
        .handle_request(UiRequest::BenchSwap {
            champion_id: ChampionId(222),
        })
        .await
        .expect("bench swap");
    assert!(matches!(swap, UiResponse::Message(m) if m.contains("Swapped")));

    // Full custom draft setup sync (runes + spells + custom item set)
    let build = match state
        .handle_request(UiRequest::GetChampionBuild {
            champion_id: ChampionId(103),
            mode: GameMode::RankedSolo,
            role: Some(Role::Mid),
        })
        .await
        .expect("build")
    {
        UiResponse::ChampionBuild(b) => *b,
        other => panic!("unexpected build response: {other:?}"),
    };
    let synced = state
        .handle_request(UiRequest::ImportCustomSetup {
            champion_id: ChampionId(103),
            runes: build.runes.clone(),
            spells: Some(build.summoner_spells),
            mode: Some(GameMode::RankedSolo),
            role: Some(Role::Mid),
            core_items: Some(build.items.core.clone()),
        })
        .await
        .expect("full custom setup sync");
    match synced {
        UiResponse::Message(msg) => {
            assert!(msg.contains("Imported"), "expected rune sync: {msg}");
            assert!(msg.contains("Spells synced"), "expected spell sync: {msg}");
            assert!(
                msg.contains("Item set synced"),
                "expected item set sync: {msg}"
            );
        }
        other => panic!("unexpected sync response: {other:?}"),
    }
}
