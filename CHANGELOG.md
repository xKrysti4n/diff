# Changelog

## Unreleased

### Added

- Windows bundle checks, native Cargo aliases and process resource sampling.
- A Criterion benchmark for augment ranking with and without a champion.
- Detached Ed25519 + SHA-256 update signature verification (`diff-sign` and strict verification in `diff-desktop`) with transactional rollback on failed portable upgrades.
- Recoverable `diff-service` connection error banner and retry flow in `diff-desktop`, plus single-instance window focus forwarding (`UiEvent::FocusWindow`).

### Changed

- Split the champion build tabs into separate rendering modules.
- Include the background service in the Windows installer and portable archive. Scope update and installer shutdown to companion processes in the application directory.
- Make `diff-service` the sole production owner of `AppCore`, League watchers, configuration, system tray, and overlay lifecycle; restrict `LocalCoreDataService` to explicit diagnostics (`DIFF_IN_PROCESS=1`) and tests.
- Unify `install.ps1` and `site/install.ps1` with Inno Setup support and release metadata verification.
- Move native icons to `assets/icons` and remove the legacy `apps/diff-app` Tauri frontend and unused Tauri/Specta dependencies.

### Fixed

- Resolve `RUSTSEC-2026-0459` in `diff-server` by upgrading `rusqlite` to `0.41` (bundled SQLite `3.54.1`).
- Prevent duplicate desktop windows, duplicate tray icons, and duplicate background watchers.
- Use the same fallback augment score in server and local recommendations.
- Recognize the desktop executable and use the Inno Setup command-line options in the PowerShell installer.

See [GitHub Releases](https://github.com/xKrysti4n/diff/releases) for published versions.
