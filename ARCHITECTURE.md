# System architecture

This document defines the production contract for diff on Windows x64. The desktop, service and overlay ship as one versioned unit. The desktop can disappear during a match without interrupting League integration or the HUD.

```mermaid
flowchart LR
    UI[diff-desktop · GPUI] <-->|UI pipe| S[diff-service · tray]
    S <-->|HUD pipe| H[diff-overlay · egui / D3D11]
    S --> C[diff-core]
    S --> L[diff-league]
    L --> Game[League Client]
    C -. optional HTTP data .-> API[diff-server · SQLite]
    UI --> W[diff-ui]
    UI --> G[diff-graphics]
```

Arrows describe runtime responsibilities. Use `cargo tree -p diff-service --depth 1` to inspect direct build dependencies.

## Ownership

| Package | Owns | Boundary |
|---|---|---|
| [diff-desktop](apps/diff-desktop/src) | GPUI shell, navigation, input and presentation models | Issues commands through `DesktopBackend`. Never starts independent production watchers. |
| [diff-service](apps/diff-service/src) | Single-instance guard, AppCore, state transitions, tray, configuration and child processes | Keeps running when the UI closes. Coordinates shutdown and restores navigation. |
| [diff-overlay](crates/diff-overlay/src) | Transparent window, hotkeys and HUD rendering | Consumes overlay messages independently of the desktop. |
| [diff-core](crates/diff-core/src) | Catalog, providers, draft rules and recommendation scoring | Keeps game logic independent of window lifetimes. |
| [diff-league](crates/diff-league/src) | LCU and live game integration | Encapsulates connection handling and game-side writes. |
| [diff-types](crates/diff-types/src) | Shared models, configuration and events | Defines the meaning of absent fields and persisted defaults. |
| [diff-ipc](crates/diff-ipc/src) | Framing, messages and protocol versions | Keeps UI and HUD channels separate. |
| [diff-ui](crates/diff-ui/src) and [diff-graphics](crates/diff-graphics/src) | GPUI tokens, widgets, image generation and scenery | Consume presentation data without owning domain state. |
| [diff-server](crates/diff-server/src) | Optional HTTP aggregation and SQLite storage | Deploys independently of the Windows bundle. |

## Process lifecycle

1. The [desktop entry point](apps/diff-desktop/src/main.rs) connects to the service or starts the adjacent executable. The [service entry point](apps/diff-service/src/main.rs) acquires the per-user instance guard before starting watchers. An incompatible or missing service must produce a recoverable error. In-process backends belong to explicit diagnostics and tests.
2. The [client](apps/diff-desktop/src/service_client.rs) initializes from a versioned snapshot, then consumes events. Fetch the catalog on demand. Reconnect from a fresh snapshot after transport loss. See [IPC](docs/ipc.md).
3. [ServiceState](apps/diff-service/src/lib.rs) handles game phases. When `close_ui_in_game` is enabled, save navigation and request UI shutdown on entry into `InGame`. Reopen only an automatically closed window and avoid duplicating a manually restored window.
4. Closing the window releases desktop resources. Exiting from the tray shuts down the service and HUD. Installed Velopack builds (`diff-companion` package, `win` channel) verify the Ed25519-signed `releases.win.json` feed before parsing, download updates through Velopack (SHA-256 verified, delta-capable) and wait for the desktop, service and overlay to stop before applying. Legacy Inno Setup builds use the existing signed GitHub updater until `install.ps1` migrates them. Updates are deferred while the game phase is `ChampSelect` or `InGame`. Settings and caches stay in `%LOCALAPPDATA%\diff`, outside the Velopack install root (`%LOCALAPPDATA%\diff-companion`). Updating the bundle requires a coordinated stop, verified artifacts and a recoverable installation.

## Extending a feature

For a statistic, define its units and missing-value behavior in the shared model. Update local and server producers, test old input and compare results. Reuse an existing response if it already carries the data. Keep formatting, sorting controls and rendering in the desktop.

See [native presentation](docs/decisions/001-gpui.md), [service ownership](docs/decisions/002-service.md) and [acceptance criteria](PLAN-GPUI.md).
