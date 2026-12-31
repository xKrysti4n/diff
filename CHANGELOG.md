# Changelog

## Unreleased

### Changed

- The homepage now follows Patyna Valley from morning to night. Choose a sky, save a wallpaper, preview the desktop and try draft, HUD and ARAM Mayhem demos without connecting to League. The README includes a theme-aware banner and an illustrated Tab preview.

## 0.5.2

### Added
- `diff-server --sync-opgg` exports Ranked Solo/Duo and ARAM rankings and builds from OP.GG, with a separate single-champion sample mode.
- `diff-server --sync-tencent` stores Tencent 101 Summoner's Rift rankings and champion builds/runes/spells/skills/matchups in SQLite (`tencent_rankings`, `tencent_champion_payloads`, `tencent_meta`) and exports the aggregated `meta-dataset.json`; `--export` and the HTTP server prefer the stored Tencent snapshot when present.
- Draft keeps team rosters and damage estimates visible in Picks, Builds and In-game. Compare projected picks, filter by matchup and sync the displayed item order.
- Standalone Draft preview with simulated picks, a Patyna match header, pick impact comparisons and the shared Builds editor. Run `cargo run --locked -p diff-desktop --example draft-preview --features draft-preview` without connecting to League.
- End-to-end live League Client & Live Client Data integration for the **Draft** view:
  - Live LCU phase tracking (`Planning`, `Banning`, `Picking`, `Finalization`) with automatic Draft tab progression, countdown timer, active-turn indicators, and hover vs lock-in differentiation.
  - Explicit live Champ Select actions directly from Draft (**Hover / Ban**, **Hover / Lock in** on your turn, and **ARAM / ARAM Mayhem bench swap**) routed through `diff-service` UI IPC (`ChampSelectAction`, `BenchSwap`).
  - One-click **Sync runes, spells & items** in Draft Setup that writes customized runes (`diff •` page), ordered summoner spells, and custom 6-slot item sets to the League Client.
  - Live **In-Game** Draft view powered by the Live Client Data API (`allPlayers` 5v5 rosters, game clock, level, KDA/CS telemetry, and owned item tracking with next-buy gold prompt).

### Changed
- Redesigned the landing page with a live WebGL Patyna hero, playable draft preview, refreshed screenshots and GitHub README.
- Desktop now connects to the hosted meta server at `https://getdiff.pages.dev` by default and reads its published Cloudflare R2 tier list and champion builds, with transparent fallback to local data when offline; the server URL remains overridable in Settings.
- Enabled live League Client detection by default (`UserConfig::default().mock_mode = false`), added immediate LCU state re-sync when turning off Mock Mode, and added a quick **LCU detected · Go Live** switch in the Draft masthead.

### Fixed
- Tier List no longer fabricates hash-derived stats and S+ entries for champion-role combinations missing from the active dataset (such as Nunu mid), and Builds/Tier List keep real snapshot runes, summoner spells and pick rates instead of overwriting them with CommunityDragon recommendations or stale Meraki play rates.
- Aligned real LCU 5v5 team slots by assigned role (and inferred enemy champion role when Riot hides enemy positions) instead of raw pick-order indices.
- Merged completed `ban` actions from LCU `session.actions` alongside `session.bans` so Ranked bans appear immediately during Ban phase, ignored `Delete` Champ Select events on lobby exit, and cleared stale draft state on dodge or match end.
- Preserved user candidate browsing and ally-role inspection across frequent LCU WebSocket ticks with deduplicated, sequence-guarded draft analysis, tier list, and build requests.

## 0.5.1

### Changed
- ARAM Mayhem overlay now fits an animated rising-embers Bayer 4×4 dither cleanly inside the beveled edges and bottom notch of each augment card, and integrates recommendations and team damage into the lobby edge.
- Updated `diff-desktop` draft deck layout, `diff-server` Riot collector, and web portal (`site/` and Cloudflare Pages functions).

## 0.5.0

### Added

- Patyna Champion Builds view in `diff-desktop` aligned with the Tier List visual system and animated landscape: width-limited three-column Overview with larger keystones and compact path icons (build variants, summoner spell alternatives with pick rates and D/F keybind swap, borderless rune trees with full 3×3 stat shards and replacement tooltips, hover/pin 1–18 skill order popup with level column tracking, item groups with total gold and recipe/combine tooltips), 6-column interactive Items shop with cross-filtered matching sets and slot hover previews, searchable `vs` lane opponent selector with Matchup Context Banner, minimum rank selector (`All ranks` through `Challenger`), 40-step Undo/Redo (`Ctrl+Z`/`Ctrl+Y`), and `Compare original` (`Space`, ignoring D/F preference).
- `ItemInfo.from` component recipe IDs populated from Data Dragon / Community Dragon (backwards-compatible default) for item recipe and combine cost tooltips.
- ARAM Mayhem statistics loaded from `czgreat/aramhex-data` (`heroes.json`, `hero_augments.json`, `hero_spells.json`, `hero_items.json`, `hero_item_holdings.json`, `core_builds.json`, `item_metadata.json`) and cached per patch for champion win/pick/game statistics, augment ratings and summoner spell pairs. Official ARAM Mayhem starting items, ordered three-item core routes, boots, finished items and 18-level skill order are loaded lazily per champion from the public Tencent Mayhem statistics endpoint (`fuwen_hero_rank`) and cached locally.
- One-click **Import build** for ARAM Mayhem that writes the champion build into the League Client as a custom item set (`/lol-item-sets/v1/item-sets/{summonerId}/sets`) together with the rune page and best-effort summoner spells. New `ImportChampionBuild` UI IPC request, plus automatic full-build import on ARAM Mayhem lock-in controlled by the `Auto-import ARAM Mayhem builds on lock-in` setting (enabled by default, with fallback to runes/spells if item-set import fails).

### Changed

- Rebuilt ARAM Mayhem augment ranking around pick-share percentiles within each rarity (90%) with Bayesian-smoothed win-rate delta (10%, prior 300 games) as tiebreaker; popular negative-win-rate traps and low-sample augments are gated out of S/S+ tiers. Champion augment tabs group recommendations by rarity, the Augments list and best-pick highlight use the same meta score, and the global augment pick-rate scale is fixed.
- ARAM Mayhem champion builds now use data-driven official starting items, ordered three-item core routes, boots, situational items and skill order instead of synthesized fallback or archetype heuristics; `czgreat/aramhex-data` supplies champion win/pick statistics, summoner spells and augment ratings. If the official build endpoint is unavailable, the app falls back to item-holding statistics with no invented starter, and own timeline-derived `diff • Riot Meta` snapshots take precedence over external build data.

### Fixed

- Grouped Builds role and mode controls with rank and opponent filters, moved Tier List navigation to the tab bar and softened the western sky transition.
- Extended the Patyna forest across wide Builds margins to remove rectangular landscape seams.
- Detect ARAM Mayhem / custom `ARAM: Chaos` (`KIWI`, queue 3270 and related queues) in the LCU draft watcher so auto-import runs the ARAM Mayhem build path instead of treating the lobby as Normal/Ranked.
- Choose the `diff-server` ARAM Mayhem core build from chronological timeline `core_sets` instead of unordered individual-item frequency, and keep situational items distinct from the selected core.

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
