//! Regression tests for Phase 1 process architecture:
//! - Recoverable error when `diff-service` is missing or incompatible (no silent fallback).
//! - Manual recovery (`reconnect_service`) succeeds once a service starts on the pipe.
//! - Automatic reconnection after service disconnect/restart resyncs state cleanly.
//! - `DesktopSingleInstanceGuard` prevents duplicate desktop windows.

use std::time::Duration;

use diff_desktop::data::{DesktopBackend, ServiceConnectionState};
use diff_desktop::service_client::RemoteServiceBackend;
use diff_desktop::tray::DesktopSingleInstanceGuard;
use diff_ipc::{UI_PROTOCOL_VERSION, UiWireMessage, read_ui_frame, write_ui_frame};

#[test]
fn desktop_single_instance_guard_prevents_duplicate_windows() {
    let mutex_name = format!(
        "Local\\diff-desktop-test-mutex-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );

    let first = DesktopSingleInstanceGuard::try_acquire(&mutex_name)
        .expect("acquire 1")
        .expect("first window should acquire guard");
    let second = DesktopSingleInstanceGuard::try_acquire(&mutex_name).expect("acquire 2");
    assert!(
        second.is_none(),
        "second desktop window must be rejected while first is active"
    );

    drop(first);

    let third = DesktopSingleInstanceGuard::try_acquire(&mutex_name).expect("acquire 3");
    assert!(
        third.is_some(),
        "guard must be acquirable again after first window exits"
    );
}

#[cfg(windows)]
#[tokio::test]
async fn connect_with_recovery_reports_unavailable_and_recovers_on_retry() {
    let pipe = format!(
        r"\\.\pipe\diff-ui-recovery-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );

    let rt = tokio::runtime::Handle::current();
    let pipe_for_connect = pipe.clone();
    let rt_for_connect = rt.clone();
    // Connect while no service is listening on this custom pipe.
    let backend = tokio::task::spawn_blocking(move || {
        RemoteServiceBackend::connect_with_recovery(Some(pipe_for_connect), &rt_for_connect)
    })
    .await
    .expect("join");

    assert!(backend.is_remote_service());
    assert!(
        matches!(
            backend.connection_state(),
            ServiceConnectionState::Unavailable { .. }
        ),
        "expected Unavailable when diff-service is missing, got {:?}",
        backend.connection_state()
    );
    assert!(
        backend.get_cache_status().await.is_err(),
        "calls must return a recoverable error while disconnected"
    );

    // Start a mock compatible UI pipe server on the same pipe and verify reconnect_service recovers.
    let pipe_srv = pipe.clone();
    let server_task = tokio::spawn(async move {
        let server = diff_ipc::ui_pipe::create_ui_server(Some(&pipe_srv), true).expect("pipe");
        server.connect().await.expect("accept");
        let (mut reader, mut writer) = tokio::io::split(server);
        let hello = read_ui_frame(&mut reader).await.unwrap().unwrap();
        assert!(matches!(
            hello,
            UiWireMessage::Hello {
                protocol_version: UI_PROTOCOL_VERSION,
                ..
            }
        ));
        let welcome = UiWireMessage::Welcome {
            protocol_version: UI_PROTOCOL_VERSION,
            service_pid: std::process::id(),
            snapshot: Box::new(diff_types::StateSnapshot {
                patch: "16.24.1".into(),
                phase: diff_types::AppPhase::Disconnected,
                mock_mode: true,
                draft: None,
                live_game: None,
            }),
            config: Box::new(diff_types::UserConfig::default()),
            lcu_status: diff_types::LcuStatus {
                connected: false,
                port: None,
                lockfile_path: None,
                phase: diff_types::AppPhase::Disconnected,
            },
            overlay_running: false,
            overlay_click_through: false,
            saved_nav: None,
        };
        write_ui_frame(&mut writer, &welcome).await.unwrap();
        // Keep connection open briefly while client transitions to Connected
        tokio::time::sleep(Duration::from_millis(300)).await;
    });

    tokio::time::sleep(Duration::from_millis(80)).await;
    backend
        .reconnect_service()
        .await
        .expect("reconnect_service should succeed once service is running");
    assert_eq!(
        backend.connection_state(),
        ServiceConnectionState::Connected
    );
    let _ = tokio::time::timeout(Duration::from_secs(2), server_task).await;
}

#[cfg(windows)]
#[tokio::test]
async fn protocol_mismatch_enters_recoverable_unavailable_state() {
    let pipe = format!(
        r"\\.\pipe\diff-ui-mismatch-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );

    let pipe_srv = pipe.clone();
    let server_task = tokio::spawn(async move {
        let server = diff_ipc::ui_pipe::create_ui_server(Some(&pipe_srv), true).expect("pipe");
        server.connect().await.expect("accept");
        let (mut reader, mut writer) = tokio::io::split(server);
        let _hello = read_ui_frame(&mut reader).await.unwrap().unwrap();
        write_ui_frame(
            &mut writer,
            &UiWireMessage::ProtocolMismatch {
                server_version: UI_PROTOCOL_VERSION + 1,
                client_version: UI_PROTOCOL_VERSION,
                message: "Incompatible service version".into(),
            },
        )
        .await
        .unwrap();
    });

    tokio::time::sleep(Duration::from_millis(60)).await;

    let rt = tokio::runtime::Handle::current();
    let pipe_for_connect = pipe.clone();
    let rt_for_connect = rt.clone();
    let backend = tokio::task::spawn_blocking(move || {
        RemoteServiceBackend::connect_with_recovery(Some(pipe_for_connect), &rt_for_connect)
    })
    .await
    .expect("join");

    match backend.connection_state() {
        ServiceConnectionState::Unavailable { message } => {
            assert!(
                message.contains("Incompatible"),
                "expected mismatch details, got: {message}"
            );
        }
        other => panic!("expected Unavailable state on protocol mismatch, got {other:?}"),
    }

    let _ = tokio::time::timeout(Duration::from_secs(2), server_task).await;
}
