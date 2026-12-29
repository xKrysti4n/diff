# Changelog

## 0.4.0

### Added

- Patyna time-aware pixel landscape in `diff-graphics` (`PatynaPreparedScene`, `PatynaEffects`, `patyna_palette`) with independent civil-time and elapsed-motion clocks, anchored 4×4 Bayer dithering, and six individually testable layers: two-depth drifting clouds, periodic daylight bird flock, staggered dusk/dawn tower window lights, twinkling night stars, forest fireflies, and 18-row rippled lake reflections.
- Patyna presentation tokens in `diff-ui` (`#0B1917` base, `#152F29` surface, `#66E5B2` accent, `#A2BEB6` secondary text, `#EFF7E9` primary text) isolated to the Tier List view and chrome without altering other views, service, IPC, or in-game HUD.
- Isolated `PatynaHeaderView` and `PatynaValleyOverlay` GPUI entities in `diff-desktop` running at ~15 FPS off the render path without invalidating the Tier List, automatically pausing when hidden, minimized, off the Tier List tab, or when Windows reduced motion (`SPI_GETCLIENTAREAANIMATION` / `DIFF_REDUCED_MOTION=1`) is enabled.
- Velopack release pipeline (`scripts/package.ps1` and release workflow) producing a one-click `diff-companion-win-Setup.exe`, self-updating portable archive, Zstandard delta updates, branded installer splash and a `releases.win.json` update feed signed with the existing Ed25519 release key. Legacy Inno Setup and portable assets remain published for transition.
- Signed Velopack `UpdateSource` in `diff-desktop` that verifies `releases.<channel>.json` against the pinned Ed25519 key before parsing, with Velopack SHA-256 package verification and delta fallback; legacy Inno installs are migrated by `install.ps1`.
- Update application is deferred while the game phase is `ChampSelect` or `InGame` and applied automatically after the match, with an in-app toast when the downloaded update is ready.
- Redesigned PowerShell bootstrap (`install.ps1` / `site/install.ps1`) with streaming download progress, speed/ETA, ANSI fallback, pre-download signature envelope verification, `-Check`/`-Update`/`-Uninstall`/`-Purge`/`-Quiet`/`-NoColor`, and a per-user `diff-app`/`diff.cmd` command shim (`diff-app`, `diff-app update`, `diff-app uninstall`, `diff-app version`).
- `latest.json` release manifest generator and `/latest` Cloudflare Pages function; redesigned site download page with a primary download button, PowerShell/winget/Scoop/portable tabs, release metadata, favicon, Open Graph image and security headers.
- Winget manifest generator and optional `wingetcreate` publishing flow, Scoop bucket manifest (`bucket/diff.json`), and optional Azure Artifact Signing / `signtool` parameters wired through `vpk pack`.
- Windows version resource metadata (`FileVersion`, `ProductVersion`, `ProductName`, `FileDescription`, `CompanyName`) embedded in `diff-desktop`.

### Changed

- Updated the Tier List masthead, filter bar, Board matrix, and Table view (including clickable Tier rail filtering, clickable role icon filtering, and 13-segment Patyna win-rate bars) to the Patyna visual system while preserving existing navigation, search, sorting, pins, tooltips, and keyboard shortcuts.
- `diff-desktop` initializes Velopack startup hooks before application startup; non-Velopack/legacy installs continue using the existing signed GitHub updater path. Release CI now installs .NET 8 SDK + pinned `vpk 1.2.161`, validates Winget manifests and `latest.json`, and tests installer helpers.

## 0.3.0

### Added

- Windows bundle checks, native Cargo aliases, `deny.toml` advisory/source policy, and multi-trial process profiling (`scripts/profile-scenarios.ps1` + GPU/thread/handle counters in `scripts/measure-processes.ps1`).
- Expanded Criterion benchmark suites covering augment ranking, draft recommendation scoring, perceptual dHash matching, build/tier list queries, IPC serialization, and Bayer 4x4 image processing.
- Detached Ed25519 + SHA-256 update signature verification (`diff-sign` with `pubkey`/`check-key`, pre-download envelope verification in `diff-desktop`, and embedded pure-.NET RFC 8032 Ed25519 verification in `install.ps1`/`site/install.ps1`) with rollback protection for both portable and installer updates.
- Recoverable `diff-service` connection error banner and retry flow in `diff-desktop`, plus single-instance window focus forwarding (`UiEvent::FocusWindow`).

### Changed

- Replace the `wgpu`/DX12 overlay backend with a native Direct3D 11 + DirectComposition `egui` renderer featuring lazy GPU/font initialization, idle `IDXGIDevice3::Trim()`, event-driven lazy OCR scanning, and reusable GDI capture buffers.
- Optimize `diff-core` (`Arc<StaticCatalog>`, pre-indexed `DraftEngine`, reusable lowercase buffer in `AugmentSynergyEngine`), `diff-graphics` (O(1) timestamped LRU image cache with bounded failure set), `diff-desktop` (bounded regional valley cache and right-sized Tokio worker pool), and `diff-service` (reused HTTP client, on-demand overlay payload building, right-sized Tokio pool).
- Refactor oversized desktop and service modules into cohesive submodules, remove dead legacy views, consolidate shared presentation and feedback helpers, eliminate all Clippy warnings (`-D warnings`), and clear all formatting baseline debt.
- Include the background service in the Windows installer and portable archive. Scope update and installer shutdown to companion processes in the application directory.
- Make `diff-service` the sole production owner of `AppCore`, League watchers, configuration, system tray, and overlay lifecycle; restrict `LocalCoreDataService` to explicit diagnostics (`DIFF_IN_PROCESS=1`) and tests.
- Unify `install.ps1` and `site/install.ps1` with Inno Setup support and Ed25519 cryptographic release verification.
- Move native icons to `assets/icons` and remove the legacy `apps/diff-app` Tauri frontend and unused Tauri/Specta dependencies.

### Fixed

- Fix infinite hidden redraw loop in `diff-overlay` caused by forwarding `WindowEvent::RedrawRequested` to `egui_winit::State::on_window_event`.
- Fix build-time `DIFF_UPDATE_PUBLIC_KEY=""` empty-string override bug in `diff-desktop` so unset CI secrets fall back safely to the embedded trusted public key.
- Resolve `RUSTSEC-2026-0459` in `diff-server` by upgrading `rusqlite` to `0.41` (bundled SQLite `3.54.1`).
- Prevent duplicate desktop windows, duplicate tray icons, and duplicate background watchers.
- Use the same fallback augment score in server and local recommendations.
- Recognize the desktop executable and use the Inno Setup command-line options in the PowerShell installer.

See [GitHub Releases](https://github.com/xKrysti4n/diff/releases) for published versions.
