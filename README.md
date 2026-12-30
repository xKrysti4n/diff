<h1 align="center">
  <img src="./.github/art/diff.svg" width="100%" alt="diff — Draft smarter. Stay in game.">
</h1>

<p align="center">
  <strong>A native League of Legends companion for Windows x64.</strong><br>
  Read the draft, send runes and spells to the client, then hold <kbd>Tab</kbd> for your build.
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe"><img src="./.github/art/download.svg" width="268" alt="Download diff for Windows x64 (.exe)"></a>
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip">Portable ZIP</a> &nbsp;·&nbsp;
  <a href="#install">PowerShell</a> &nbsp;·&nbsp;
  <a href="#overlay">Hotkeys</a> &nbsp;·&nbsp;
  <a href="https://github.com/xKrysti4n/diff/releases/latest">Release notes</a> &nbsp;·&nbsp;
  <a href="./CONTRIBUTING.md">Contribute</a>
</p>

## Last pick. Ten seconds left.

Your team has locked in four physical damage dealers. You’re mid. Who fits the comp, and can you get the right runes in time?

**01 &nbsp; Read the draft** &nbsp; Watch the damage split change as picks come in. Compare suggested counters against the enemy mid, then check how each pick fits your team.

![Example draft showing Syndra adding magic damage alongside Riven, Lee Sin, Jinx and Senna](./.github/art/draft.svg)

**02 &nbsp; Lock in** &nbsp; Press <kbd>Ctrl</kbd> + <kbd>K</kbd> to find your champion. Check the matchup, review the build and import runes and summoner spells directly into the League client.

**03 &nbsp; First recall** &nbsp; Hold <kbd>Tab</kbd> to check your next item or skill. Release it and the HUD disappears. You can close the desktop window for the entire match.

<details>
<summary><strong>Playing ARAM Mayhem instead?</strong></summary>

Follow the bench during champ select. When the game offers three augments, compare them for your champion. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>A</kbd> to search by name, or move the recommendations above the cards with <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd>.

</details>

<details>
<summary><strong>Just browsing the meta?</strong></summary>

Switch between Ranked Solo/Duo, ARAM, ARAM Mayhem and Arena. Use the board for a quick tier overview or the table to compare win, pick and ban rates. Open a champion to see item paths, skill order and matchups.

</details>

<a id="install"></a>

## Install

Run the [Windows installer](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe) or use the [PowerShell bootstrap](install.ps1) to install for your account and add the `diff-app` command.

```powershell
irm https://getdiff.pages.dev/install | iex
```

Open League and set **Video → Window Mode → Borderless** so Windows can draw the HUD over the game.

<details>
<summary>Portable builds, Scoop, updates and local files</summary>

- **Portable** — Extract the [ZIP](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip) into one folder and run `diff.exe`. Exit from the tray before replacing files.
- **Scoop** — Run `scoop bucket add diff https://github.com/xKrysti4n/diff` followed by `scoop install diff`. Check the [bucket version](bucket/diff.json) if you need the latest build.
- **PowerShell** — Use `diff-app version`, `diff-app update` or `diff-app uninstall`. PowerShell reserves `diff` for `Compare-Object`.
- **Updates** — Installed builds defer updates during champ select and matches. The bootstrap migrates older Inno Setup installs.
- **Files** — The installer uses `%LOCALAPPDATA%\diff-companion`. Settings, favorites and caches live separately in `%LOCALAPPDATA%\diff`.

</details>

<a id="overlay"></a>

## Hotkeys

| In game | Action |
| --- | --- |
| Hold <kbd>Tab</kbd> | Peek at the HUD |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> | Pin or unpin the HUD |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>L</kbd> | Switch between click-through and interactive mode |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>A</kbd> | Pin the HUD and focus augment search |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> | Move recommendations onto or above augment cards |

On the desktop, <kbd>Ctrl</kbd> + <kbd>K</kbd> opens the command palette. To stop everything, exit diff from the system tray.

<a id="architecture"></a>

## Why the HUD survives closing the app

The **[GPUI desktop](apps/diff-desktop/src)** is one of two windows into the same match. A [Rust service](apps/diff-service/src) in the tray owns the League connection and sends game state over [Windows named pipes](docs/ipc.md). The [overlay](crates/diff-overlay/src) runs in its own process, draws with egui and Direct3D 11, and pauses continuous redraws while hidden.

<details>
<summary><strong>Build all three processes from source</strong></summary>

On Windows x64, install rustup, Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. Exit any installed copy from the tray. In PowerShell, from the repository root, run

```powershell
rustup component add rustfmt clippy
cargo build-bundle
.\target\release\diff-desktop.exe
```

Keep the three executables together. The desktop starts the adjacent service on launch.

[Development](docs/development.md) · [Architecture](ARCHITECTURE.md) · [Design](DESIGN.md) · [Testing](docs/testing.md) · [Performance](docs/performance.md) · [Packaging](docs/release.md)

</details>

<details>
<summary><strong>Data sources and self-hosting</strong></summary>

Riot Data Dragon and CommunityDragon provide game assets and static data. ARAM Mayhem uses [czgreat/aramhex-data](https://github.com/czgreat/aramhex-data) (CC BY-NC 4.0) and Tencent game statistics. The desktop uses the hosted meta dataset by default and falls back to local data when entries are unavailable.

See the [meta server guide](docs/meta-server.md) to run the optional Axum and SQLite backend.

</details>

---

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/issues/new/choose">Report a bug or pitch an idea</a> &nbsp;·&nbsp;
  <a href="./ROADMAP.md">Roadmap</a> &nbsp;·&nbsp;
  <a href="./LICENSE">MIT license</a> &nbsp;·&nbsp;
  Built by <a href="https://github.com/xKrysti4n">xKrysti4n</a>
</p>

<p align="center"><sub>diff is an unofficial project and is not endorsed by Riot Games. League of Legends and Riot Games are trademarks or registered trademarks of Riot Games, Inc.</sub></p>
