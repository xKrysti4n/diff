# Service and HUD measurements

Recorded 2026-12-29 on AMD Ryzen 7 5700X, Radeon RX 6800 driver 32.0.21045.16010, Windows 11 build 26300, 96 DPI and Rust 1.101.0 MSVC.

## Release process measurements

Private working set in MB. An em dash means the process was absent.

| Scenario | Service | Desktop | HUD | Total |
|---|---:|---:|---:|---:|
| Idle service with catalog and ARAM data | 5.8 | — | — | 5.8 |
| Tier List open | 7.4 | 53.4 | — | 60.8 |
| Match, UI closed, DX12 at 1920×1080 | 6.7 | — | 168.1 | 174.8 |

The idle service used 7.0 MB of private bytes. Warm launch to an interactive list took 126 ms. A second service exited with code zero while the first remained active. Closing the desktop left the service and HUD running.

## Test evidence

The IPC suite passed both frame round trips. The desktop suite passed 14 cases covering Tier List, views and updater version comparison. All six service cases passed.

- `stage3_handshake_rejects_mismatched_protocol_version`
- `stage3_nav_state_persists_across_ui_restart_during_match`
- `stage3_close_ui_in_game_and_auto_reopen_after_match`
- `stage3_single_instance_guard_prevents_duplicates`
- `stage3_tray_shutdown_notifies_ui_and_stops_service`
- `stage3_named_pipe_reconnect_after_service_restart`

The test used separate UI and HUD pipes, UI protocol version 1 and a per-user mutex. The UI received a snapshot, incremental events and an on-demand catalog. The close-during-match preference defaulted to false. Manual tray restoration suppressed automatic reopening after the match.
