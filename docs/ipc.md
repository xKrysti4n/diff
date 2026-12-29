# Local IPC contract

| Windows named pipe | Definitions | Maximum payload |
|---|---|---|
| `diff-ui-ipc-v1` | [UI protocol](../crates/diff-ipc/src/ui.rs) | 32 MiB |
| `diff-ipc-v1` | [HUD protocol](../crates/diff-ipc/src/lib.rs) | 4 MiB |

## Desktop session

The desktop sends `Hello` with its PID and `UI_PROTOCOL_VERSION`. The service replies with `Welcome` or `ProtocolMismatch`. Welcome carries the service PID, application snapshot, configuration, LCU and overlay status, and saved navigation. Fetch the catalog separately with `GetCatalog`. When a desktop client is already connected, tray and secondary launch requests send `UiEvent::FocusWindow` instead of spawning a duplicate desktop process.

A UI frame starts with the JSON byte length as a four-byte big-endian integer. Reject oversized payloads before allocating. Match requests and responses by ID because `UiEvent` messages can arrive between them.

On disconnect, resolve pending requests with an error and obtain a fresh snapshot before resuming incremental events. A timeout does not establish whether a game-side write took effect. Reconcile state before retrying.

## Changing the contract

1. Review `UiWireMessage`, `UiRequest`, `UiResponse`, `UiEvent`, `ServiceState::handle_request` and the desktop adapter together.
2. Test older payloads before adding a default. Bump the protocol version for incompatible changes and verify rejection. Decide separately whether the pipe name must change.
3. Cover malformed lengths, disconnects, restarts and interleaved responses. Run `cargo test --locked -p diff-ipc -p diff-service`. Verify tray and window behavior separately for lifecycle changes.
