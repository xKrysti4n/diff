# Changelog

## Unreleased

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
