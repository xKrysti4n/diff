<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/hero-dark.png">
    <img src="./assets/hero-light.png" alt="diff — League of Legends companion, built for champ-select speed" width="100%">
  </picture>
</p>

<p align="center">
  A native Rust &amp; GPUI companion for <b>League of Legends</b> on <b>Windows x64</b> — with tier lists, 1-click LCU sync, live draft analysis, ARAM Mayhem augments, and a Direct3D 11 overlay (<a href="#install">install</a> · <a href="#overlay">hotkeys</a> · <a href="#architecture">architecture</a> · <a href="#faq">FAQ</a>).
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/xKrysti4n/diff?style=flat-square&color=2e2e2e&labelColor=161616"></a>
  <a href="https://github.com/xKrysti4n/diff/actions/workflows/release.yml"><img alt="Windows Build" src="https://img.shields.io/github/actions/workflow/status/xKrysti4n/diff/release.yml?style=flat-square&label=windows%20x64&color=239f50&labelColor=161616"></a>
  <a href="https://www.rust-lang.org"><img alt="Rust 2024" src="https://img.shields.io/badge/Rust-Edition%202024-2e2e2e?style=flat-square&logo=rust&logoColor=white&labelColor=161616"></a>
  <a href="./crates/diff-overlay/src/renderer_d3d11.rs"><img alt="Direct3D 11 overlay" src="https://img.shields.io/badge/Overlay-D3D11%20%2B%20DirectComposition-2e2e2e?style=flat-square&labelColor=161616"></a>
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/github/license/xKrysti4n/diff?style=flat-square&color=2e2e2e&labelColor=161616"></a>
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest"><img alt="Download from GitHub Releases" src="https://img.shields.io/badge/GitHub%20Releases-Download%20.exe-161616?style=for-the-badge&logo=github&logoColor=white&labelColor=2e2e2e"></a>&emsp;<a href="#install"><img alt="Install on Windows" src="https://img.shields.io/badge/Windows-Installation-161616?style=for-the-badge&logo=powershell&logoColor=white&labelColor=2e2e2e"></a>&emsp;<a href="https://github.com/xKrysti4n/diff/stargazers"><img alt="GitHub Stars" src="https://img.shields.io/github/stars/xKrysti4n/diff?style=for-the-badge&logo=github&label=Star&color=161616&labelColor=2e2e2e"></a>
</p>

<p align="center">
  <sub>Zero Electron · Zero Overwolf · Native Rust + Direct3D 11 Transparent HUD · LCU &amp; Live Client integration.</sub>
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

<h3 align="center">In-Game Overlay</h3>

<p align="center">
  Hold <b>Tab</b> to check your build and augment choices, or press <b>Ctrl + Shift + D</b> to keep the HUD visible.<br>
  The overlay runs in its own Rust process using <b>egui, Direct3D 11 and DirectComposition</b>. It initializes graphics resources on first use and pauses continuous redraws while hidden. You can close the desktop window and keep the HUD running.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./assets/f-overlay-dark.png">
    <img src="./assets/f-overlay-light.png" width="100%" alt="diff-overlay Direct3D 11 transparent in-game HUD showing live build, ARAM Mayhem augment cards, and global hotkeys">
  </picture>
</p>

<br>

---

<a id="install"></a>

## Install on Windows x64

Open PowerShell and run the signed installer:

```powershell
irm https://getdiff.pages.dev/install | iex
```

No admin rights are required. The bootstrap verifies the release with the pinned Ed25519 key, installs to `%LOCALAPPDATA%\diff-companion` (migrating legacy Inno Setup installs automatically), installs the `diff-app` command (`diff-app`, `diff-app update`, `diff-app uninstall`, `diff-app version`; `diff.cmd` also works, while PowerShell reserves the plain `diff` alias for `Compare-Object`) and launches the app. Settings and favorites stay in `%LOCALAPPDATA%\diff`.

Alternatives:

- **Winget:** `winget install --id xKrysti4n.diff -e` (manifest published from the release workflow).
- **Scoop:** `scoop bucket add diff https://github.com/xKrysti4n/diff` then `scoop install diff`.
- **Manual:** download `diff-companion-win-Setup.exe` or the self-updating `diff-companion-win-Portable.zip` from [GitHub Releases](https://github.com/xKrysti4n/diff/releases/latest). For the portable archive, extract it into one folder and run `diff.exe`.

Installed builds use Velopack for one-click installation and signed delta updates. Legacy `diff-<version>-setup.exe` and `*-windows-x86_64-portable.zip` assets remain available for transition from older Inno Setup/portable installs. Close the app from the tray before replacing a portable build.

<a id="overlay"></a>

## Keyboard Shortcuts

| Shortcut | Scope | Action |
| :--- | :--- | :--- |
| **`Hold TAB`** | In-Game Overlay | Show the HUD while holding TAB |
| **`Ctrl + Shift + D`** | In-Game Overlay | Pin / unpin the overlay visible without holding `TAB` |
| **`Ctrl + Shift + L`** | In-Game Overlay | Toggle click-through lock (`WS_EX_TRANSPARENT` + `WS_EX_NOACTIVATE`) |
| **`Ctrl + Shift + A`** | In-Game Overlay | Pin, unlock, and focus instant **ARAM Mayhem** augment search |
| **`Ctrl + K`** | Desktop App | Open the global **Command Palette** to jump to any champion or view |

---

## Architecture

The GPUI desktop connects to a per-user background process over Windows named pipes. The service can keep the overlay running while the main window is closed. The service owns League integration, configuration and game state; updates are verified against the pinned Ed25519 release key, applied by Velopack after the service and overlay stop, and deferred while a match is in progress. See the [production contract](ARCHITECTURE.md).

## Build from source

Use Windows x64, Visual Studio Build Tools with Desktop development with C++, a Windows SDK, rustup, and (for release packaging) the .NET 8 SDK with `dotnet tool install -g vpk --version 1.2.161` plus Inno Setup 6. Run from the repository root in PowerShell.

```powershell
rustup component add rustfmt clippy
cargo build-bundle
.\target\release\diff-desktop.exe
```

| Working on | Guide |
| --- | --- |
| First change | [Development and Rust tools](docs/development.md) · [Agent instructions](AGENTS.md) |
| Code boundaries | [Architecture](ARCHITECTURE.md) · [IPC](docs/ipc.md) |
| Interface | [Design system](DESIGN.md) · [Desktop acceptance criteria](PLAN-GPUI.md) |
| Verification | [Testing](docs/testing.md) · [Performance](docs/performance.md) |
| Delivery | [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md) · [Release procedure](docs/release.md) |

<details>
<summary><b>Optional Meta Backend (<code>diff-server</code>)</b></summary>
<br>

`diff` works out of the box with the hosted meta API at `https://getdiff.pages.dev` (published from `meta-dataset.json` to Cloudflare R2), falling back transparently to local data when the server is unreachable or lacks a mode/champion. Override the server URL in **Settings → Remote Meta Server URL**, and optionally self-host the Axum + SQLite aggregator in [`crates/diff-server`](./crates/diff-server):

```powershell
# Start the HTTP meta server
cargo run -p diff-server

# One-shot Riot Match-V5 sync & export to meta-dataset.json
$env:RIOT_API_KEY = "RGAPI-..."
cargo run -p diff-server -- --sync

# One-shot Tencent 101 Summoner's Rift sync & export to meta-dataset.json
cargo run -p diff-server -- --sync-tencent
```

Point the desktop app to your server in **Settings → Meta Server URL**.

</details>

## FAQ

- **How does the overlay work?**
  It renders in a separate transparent window. Use Borderless mode so Windows can composite it above the game.
- **Where do game assets &amp; ARAM Mayhem statistics come from?**
  Static champion, item, rune, and spell data come from Riot **Data Dragon** and **CommunityDragon**; ARAM Mayhem statistics are powered by [`czgreat/aramhex-data`](https://github.com/czgreat/aramhex-data) (CC BY-NC 4.0) and official Mayhem build statistics from Tencent's public game statistics endpoint, cached locally per patch/champion.
- **Can I test or develop without an active League match?**
  Yes — use the mock scenarios or run the [native tests](docs/testing.md).

---

<p align="center">
  <sub><code>diff</code> is an unofficial open-source companion and is not endorsed by Riot Games. League of Legends and Riot Games are trademarks or registered trademarks of Riot Games, Inc.<br><a href="./LICENSE">MIT License</a> &copy; 2026 <a href="https://github.com/xKrysti4n">xKrysti4n</a>.</sub>
</p>
