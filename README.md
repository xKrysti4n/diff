<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/hero-dark.png">
    <img src="./assets/hero-light.png" alt="diff — League of Legends companion, built for champ-select speed" width="100%">
  </picture>
</p>

<p align="center">
  A native Rust &amp; Tauri v2 companion for <b>League of Legends</b> on <b>Windows x64</b> — with tier lists, 1-click LCU sync, live draft analysis, ARAM Mayhem augments, and a DirectX 12 overlay (<a href="#install">install</a> · <a href="#overlay">hotkeys</a> · <a href="#architecture">architecture</a> · <a href="#faq">FAQ</a>).
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/xKrysti4n/diff?style=flat-square&color=2e2e2e&labelColor=161616"></a>
  <a href="https://github.com/xKrysti4n/diff/actions/workflows/release.yml"><img alt="Windows Build" src="https://img.shields.io/github/actions/workflow/status/xKrysti4n/diff/release.yml?style=flat-square&label=windows%20x64&color=239f50&labelColor=161616"></a>
  <a href="https://www.rust-lang.org"><img alt="Rust 2024" src="https://img.shields.io/badge/Rust-Edition%202024-2e2e2e?style=flat-square&logo=rust&logoColor=white&labelColor=161616"></a>
  <a href="https://v2.tauri.app"><img alt="Tauri v2" src="https://img.shields.io/badge/Tauri-v2-2e2e2e?style=flat-square&logo=tauri&logoColor=white&labelColor=161616"></a>
  <a href="https://wgpu.rs"><img alt="DX12 Overlay" src="https://img.shields.io/badge/Overlay-DX12%20wgpu%20%2B%20egui-2e2e2e?style=flat-square&labelColor=161616"></a>
  <a href="https://react.dev"><img alt="React 19" src="https://img.shields.io/badge/React-19-2e2e2e?style=flat-square&logo=react&logoColor=white&labelColor=161616"></a>
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/xKrysti4n/diff?style=flat-square&color=2e2e2e&labelColor=161616"></a>
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest"><img alt="Download from GitHub Releases" src="https://img.shields.io/badge/GitHub%20Releases-Download%20.exe-161616?style=for-the-badge&logo=github&logoColor=white&labelColor=2e2e2e"></a>&emsp;<a href="#install"><img alt="Install via PowerShell" src="https://img.shields.io/badge/PowerShell-1--Line%20Install-161616?style=for-the-badge&logo=powershell&logoColor=white&labelColor=2e2e2e"></a>&emsp;<a href="https://github.com/xKrysti4n/diff/stargazers"><img alt="GitHub Stars" src="https://img.shields.io/github/stars/xKrysti4n/diff?style=for-the-badge&logo=github&label=Star&color=161616&labelColor=2e2e2e"></a>
</p>

<p align="center">
  <sub>Zero Electron · Zero Overwolf · Native Rust + DirectX 12 Transparent HUD · 100% Vanguard-safe official LCU &amp; Live Client APIs · Signed Auto-Updates.</sub>
</p>

<br>

<h3 align="center">Tier Lists, Champion Builds &amp; 1-Click LCU Sync</h3>

<p align="center">
  Browse live meta rankings across <b>Ranked Solo/Duo, ARAM, ARAM Mayhem, and Arena</b> in Board or Table view with instant role and Elo filtering.<br>
  Open any champion for region-reactive <b>Bayer 4×4 obsidian</b> pages featuring core item paths, full 1–18 skill order, matchup win-rate deltas, and <b>1-click Rune &amp; Summoner Spell import</b> directly into the League Client.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/f-tierlist-builds-dark.png">
    <img src="./assets/f-tierlist-builds-light.png" width="100%" alt="diff Tier List and Champion Builds with Bayer splash header, 1-click LCU rune import, core items, skill order, and matchup deltas">
  </picture>
</p>

<br>

<h3 align="center">Live Draft Analysis &amp; ARAM Mayhem Augments</h3>

<p align="center">
  Track picks, bans, and ARAM benches in real time as Champ Select unfolds — with live <b>win-probability estimation</b>, <b>Physical / Magic / True damage balance</b>, and counter-pick recommendations.<br>
  In <b>ARAM Mayhem</b> and <b>Arena</b>, compare all three Prismatic, Gold, or Silver augment choices side by side using 64M+ match statistics and perceptual <b>64-bit dHash</b> icon matching.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/f-draft-augments-dark.png">
    <img src="./assets/f-draft-augments-light.png" width="100%" alt="diff Live Draft Analysis with damage profile and pick recommendations alongside ARAM Mayhem 3-card Augment comparison">
  </picture>
</p>

<br>

<h3 align="center">Zero-Flicker Native DirectX 12 In-Game Overlay</h3>

<p align="center">
  Engineered as an independent native Rust process (<code>diff-overlay</code>) powered by <b>wgpu (DX12)</b> and <b>egui</b> over a premultiplied-alpha swapchain.<br>
  When hidden, the overlay clears its swapchain to transparent instead of toggling Win32 window visibility — <b>zero <code>ShowWindow</code> churn, zero taskbar icon, zero FPS stutter</b>, synchronized live over Windows Named Pipe IPC.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/f-overlay-dark.png">
    <img src="./assets/f-overlay-light.png" width="100%" alt="diff-overlay DirectX 12 transparent in-game HUD showing live build, ARAM Mayhem augment cards, and global hotkeys">
  </picture>
</p>

<br>

---

<a id="install"></a>

## Install in 10 Seconds

**Windows 10 / 11 (64-bit) — PowerShell (no Administrator required)**

```powershell
irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex
```

Downloads the latest signed NSIS installer from [GitHub Releases](https://github.com/xKrysti4n/diff/releases/latest), cleanly closes any running instance, and installs `diff` (alongside the bundled `diff-overlay.exe`) for the current user under `%LOCALAPPDATA%\diff`.

### Optional Install Flags

```powershell
# Install without launching immediately
$env:DIFF_NO_LAUNCH = "1"; irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex

# Install a specific release tag
$env:DIFF_VERSION = "v0.1.0"; irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex
```

Or download the `*-setup.exe` installer manually from [GitHub Releases](https://github.com/xKrysti4n/diff/releases/latest).

> [!TIP]
> **Try everything without opening League of Legends:** switch the built-in **Mock Scenario** selector in the top bar between **Ranked Draft**, **ARAM Mayhem Draft**, and **ARAM Mayhem In-Game** to preview live draft scoring, augment cards, and the DX12 overlay immediately.

### Automatic Updates

`diff` checks GitHub Releases (`latest.json`) automatically in the background via `@tauri-apps/plugin-updater` and verifies every package cryptographically with **Minisign** before installing. You can also trigger an update check anytime in **Settings**.

---

<a id="overlay"></a>

## Keyboard Shortcuts

| Shortcut | Scope | Action |
| :--- | :--- | :--- |
| **`Hold TAB`** | In-Game Overlay | Peek the DX12 overlay while held (syncs naturally with League's scoreboard) |
| **`Ctrl + Shift + D`** | In-Game Overlay | Pin / unpin the overlay visible without holding `TAB` |
| **`Ctrl + Shift + L`** | In-Game Overlay | Toggle click-through lock (`WS_EX_TRANSPARENT` + `WS_EX_NOACTIVATE`) |
| **`Ctrl + Shift + A`** | In-Game Overlay | Pin, unlock, and focus instant **ARAM Mayhem** augment search |
| **`Ctrl + K`** | Desktop App | Open the global **Command Palette** to jump to any champion or view |

---

<a id="architecture"></a>

<details>
<summary><b>Architecture &amp; Workspace Crates</b></summary>
<br>

```text
League Client (LCU · 127.0.0.1)           Live Client Data API (127.0.0.1:2999)
        │ Lockfile + Loopback HTTPS                 │ Active match telemetry
        │ + WAMP WebSocket watcher                  │ (champion, level, items)
        ▼                                           ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  diff Desktop App (Tauri v2 · Rust Edition 2024 · React 19 + Tailwind v4) │
│   ├─ diff-league : LCU client, rune/spell importer, fixture replay, mocks │
│   ├─ diff-core   : DDragon/CDragon catalog, DraftEngine, AugmentSynergy   │
│   └─ tauri-specta: End-to-end type-safe Rust ⇄ TypeScript IPC bindings    │
└────────────────────────────────────┬───────────────────────────────────────┘
                                     │ Windows Named Pipe (\\.\pipe\diff-ipc-v1)
                                     │ 4-byte length-prefixed JSON frames
                                     ▼
┌────────────────────────────────────────────────────────────────────────────┐
│  diff-overlay (Standalone Native Process · wgpu DX12 + egui + Win32)      │
│   └─ DxgiFromVisual premultiplied alpha · Read-only GetAsyncKeyState      │
└────────────────────────────────────────────────────────────────────────────┘
```

| Crate / App | Responsibility |
| :--- | :--- |
| [`apps/diff-app`](./apps/diff-app) | Tauri v2 desktop shell + React 19 / TypeScript / Tailwind v4 UI following the **Obsidian Dither Design System** ([`DESIGN.md`](./DESIGN.md)) |
| [`crates/diff-overlay`](./crates/diff-overlay) | Standalone native DX12 transparent overlay (`wgpu` + `egui`) with Build, Champ Select, Status Bar, and Augment Cards widgets |
| [`crates/diff-core`](./crates/diff-core) | Core domain engine: Data Dragon & CommunityDragon catalog cache, `DraftEngine`, `AramHexStore`, `AugmentSynergyEngine`, 64-bit `dhash_64` icon detector |
| [`crates/diff-league`](./crates/diff-league) | Official LCU lockfile discovery, WAMP WebSocket watcher, 1-click rune/spell import, Live Client Data poller, offline LCU fixture recorder/replayer & mocks |
| [`crates/diff-ipc`](./crates/diff-ipc) | Length-prefixed JSON framing over Windows Named Pipes (`\\.\pipe\diff-ipc-v1`) between the desktop app and `diff-overlay` |
| [`crates/diff-types`](./crates/diff-types) | Shared domain models, events, and `specta`-annotated DTOs exported cleanly to TypeScript |
| [`crates/diff-server`](./crates/diff-server) | Optional `axum` + SQLite (`rusqlite`) meta server & Riot Match-V5 collector (`--sync` exports `meta-dataset.json`) |

</details>

<details>
<summary><b>Build from Source</b></summary>
<br>

Requires **Rust** (Windows MSVC toolchain, Edition 2024), **Bun**, and the **WebView2** runtime (pre-installed on Windows 10/11).

```powershell
# 1. Install frontend dependencies
cd apps/diff-app
bun install

# 2. Run in development mode (builds diff-overlay + starts Vite & Tauri)
bun run tauri dev

# 3. Build a signed/unsigned production NSIS installer
bun run tauri build
```

Run workspace tests:

```powershell
cargo test --workspace
```

</details>

<details>
<summary><b>Optional Meta Backend (<code>diff-server</code>)</b></summary>
<br>

`diff` works out of the box with local & remote datasets, and also includes an optional self-hostable Axum + SQLite aggregator in [`crates/diff-server`](./crates/diff-server):

```powershell
# Start the HTTP meta server
cargo run -p diff-server

# One-shot Riot Match-V5 sync & export to meta-dataset.json
$env:RIOT_API_KEY = "RGAPI-..."
cargo run -p diff-server -- --sync
```

Point the desktop app to your server in **Settings → Meta Server URL**.

</details>

<details>
<summary><b>Releasing a New Version</b></summary>
<br>

[`.github/workflows/release.yml`](./.github/workflows/release.yml) runs automatically on pushes to `main`, on `v*` tags, or manually via `workflow_dispatch`:

1. Bump the version in [`apps/diff-app/src-tauri/tauri.conf.json`](./apps/diff-app/src-tauri/tauri.conf.json), [`Cargo.toml`](./Cargo.toml), and [`apps/diff-app/package.json`](./apps/diff-app/package.json).
2. Commit and push to `main` (and optionally push a matching tag):
   ```powershell
   git tag v0.1.1
   git push origin main --tags
   ```
3. GitHub Actions compiles the frontend, `diff-overlay.exe`, and the Windows NSIS installer, signs updater artifacts with `TAURI_SIGNING_PRIVATE_KEY`, and publishes the release alongside `latest.json` so existing installs auto-update.

</details>

<a id="faq"></a>

<details>
<summary><b>FAQ &amp; Vanguard Safety</b></summary>
<br>

- **Is `diff` safe with Riot Vanguard?**
  Yes. `diff` communicates exclusively with Riot's official local **League Client API (LCU)** on `127.0.0.1` and the official **Live Client Data API** on `127.0.0.1:2999`. The DX12 overlay renders in its own separate transparent window above the desktop using standard Win32/DXGI APIs and read-only `GetAsyncKeyState` hotkeys — it never injects DLLs, hooks DirectX inside League, or reads game memory.
- **Why Rust + Tauri v2 instead of Electron or Overwolf?**
  No Overwolf runtime, no ad overlays, and no bundled Chromium process eating hundreds of megabytes of RAM while you play. The overlay itself is a dedicated `wgpu` + `egui` binary that does zero UI work while hidden.
- **Does it work in Borderless / Windowed mode?**
  Yes — like all non-injecting transparent overlays, run League in **Borderless** mode so Windows DWM composites `diff-overlay` cleanly on top of the game.
- **Where do game assets &amp; ARAM Mayhem statistics come from?**
  Static champion, item, rune, and spell data come from Riot **Data Dragon** and **CommunityDragon**; ARAM Mayhem statistics are powered by [`czgreat/aramhex-data`](https://github.com/czgreat/aramhex-data) (CC BY-NC 4.0) and cached locally per patch.
- **Can I test or develop without an active League match?**
  Yes — use the built-in **Mock Scenarios** in the app header, or record and replay real LCU sessions via the **LCU Fixture Recorder** in Settings.

</details>

---

<p align="center">
  <sub><code>diff</code> is an unofficial open-source companion and is not endorsed by Riot Games. League of Legends and Riot Games are trademarks or registered trademarks of Riot Games, Inc.<br><a href="./LICENSE">MIT License</a> &copy; 2026 <a href="https://github.com/xKrysti4n">xKrysti4n</a>.</sub>
</p>
