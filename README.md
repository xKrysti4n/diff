<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest">
    <img src="./.github/art/hero.png" width="100%" alt="diff — Win the draft. Stay in game. Native Rust League of Legends companion for Windows x64.">
  </a>
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/xKrysti4n/diff?style=flat-square&labelColor=14151c&color=4ade80"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-60a5fa?style=flat-square&labelColor=14151c">
  <img alt="Rust + GPUI" src="https://img.shields.io/badge/Rust-GPUI-e6b968?style=flat-square&labelColor=14151c&logo=rust&logoColor=white">
  <img alt="Overlay D3D11" src="https://img.shields.io/badge/Overlay-Direct3D%2011-a78bfa?style=flat-square&labelColor=14151c">
  <a href="./LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-52525b?style=flat-square&labelColor=14151c"></a>
</p>

<p align="center">
  <strong>Zero Electron</strong> &nbsp;·&nbsp; <strong>GPUI</strong> desktop &nbsp;·&nbsp; <strong>Direct3D 11</strong> HUD &nbsp;·&nbsp; <strong>1-click</strong> LCU runes &amp; spells &nbsp;·&nbsp; <strong>Ranked · ARAM · Mayhem · Arena</strong>
</p>

<table width="100%" align="center">
<tr>
<td width="25%" align="center" valign="middle" bgcolor="#0e0f14"><a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe"><strong>DOWNLOAD .EXE</strong><br><sub>Windows x64 Installer</sub></a></td>
<td width="25%" align="center" valign="middle" bgcolor="#0e0f14"><a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip"><strong>PORTABLE .ZIP</strong><br><sub>Extract &amp; run diff.exe</sub></a></td>
<td width="25%" align="center" valign="middle" bgcolor="#0e0f14"><a href="#quick-install"><strong>POWERSHELL</strong><br><sub>One-line CLI bootstrap</sub></a></td>
<td width="25%" align="center" valign="middle" bgcolor="#0e0f14"><a href="./ARCHITECTURE.md"><strong>ARCHITECTURE</strong><br><sub>3-process Rust engine</sub></a></td>
</tr>
</table>

<a id="quick-install"></a>

```powershell
irm https://getdiff.pages.dev/install | iex
```

<p align="center">
  <sub>Installs for your user account and adds <code>diff-app</code> · Also available via <a href="./docs/windows.md#install">Scoop</a> · Set League to <strong>Borderless</strong> so Windows can draw the HUD.</sub>
</p>

<br>

<h3 align="center">One native app. Four game modes.</h3>

<p align="center">
  Switch between <strong>Ranked Solo/Duo</strong>, <strong>ARAM</strong>, <strong>ARAM Mayhem</strong> (64M+ match augment dataset), and <strong>Arena</strong>.<br>
  Press <kbd>Ctrl</kbd> + <kbd>K</kbd> from anywhere to jump straight to a champion, compare matchups, and sync runes to the client.
</p>

<p align="center">
  <img src="./.github/art/showcase-views.png" width="100%" alt="diff desktop views: Tier List board, Ahri champion build with runes and items, and ARAM Mayhem augment index">
</p>

<p align="center">
  <sub>Full captures: <a href="./.github/art/draft.png">Live Draft</a> · <a href="./.github/art/tierlist.png">Tier List</a> · <a href="./.github/art/champion.png">Champion Builds</a> · <a href="./.github/art/augments.png">ARAM Mayhem Augments</a></sub>
</p>

<br>

<h3 align="center">Hold Tab. Close the desktop.</h3>

<p align="center">
  <code>diff-service</code> stays resident in the system tray over Windows Named Pipes while <code>diff-overlay</code> draws directly on <strong>Direct3D 11 + DirectComposition</strong>.<br>
  Close the desktop window during a match — your live build path, next skill up, and ARAM Mayhem augment scores stay a keypress away.
</p>

<p align="center">
  <img src="./.github/art/showcase-hud.png" width="100%" alt="diff-overlay Direct3D 11 in-game HUD showing live build, ARAM Mayhem augment recommendations, 3-process architecture, and hotkeys">
</p>

<br>

## Under the hood

| Layer | Implementation |
| --- | --- |
| **Desktop** | Rust + **GPUI** — Obsidian Dither design system, Space Grotesk &amp; JetBrains Mono, ordered Bayer 4×4 dithering |
| **Overlay** | Native **Direct3D 11 + DirectComposition + egui** — premultiplied swapchain, `0` `ShowWindow` calls on `Tab`, `IDXGIDevice3::Trim()` on hide |
| **Service** | Single-instance tray daemon (`diff-service`) owning League Client (LCU), Live Client Data, and dual Named Pipe IPC |
| **Client Sync** | One-click Rune Page, Summoner Spell, and Item Set import directly into the League Client |
| **Updates** | Ed25519-signed **Velopack** delta updates — automatically deferred during champ select and active matches |

<details>
<summary><strong>Build from source (Windows x64)</strong></summary>

Install Rust via `rustup`, Visual Studio Build Tools (**Desktop development with C++**), and the Windows SDK, then run from the repo root:

```powershell
rustup component add rustfmt clippy
cargo build-bundle
.\target\release\diff-desktop.exe
```

Keep `diff-desktop.exe`, `diff-service.exe`, and `diff-overlay.exe` together — the desktop launches the adjacent service automatically. See [docs/development.md](./docs/development.md) and [docs/testing.md](./docs/testing.md).

</details>

<details>
<summary><strong>All hotkeys, Scoop, local paths &amp; data credits</strong></summary>

Full Windows install options, Scoop bucket, hotkey reference, `%LOCALAPPDATA%` paths, and Riot Data Dragon / CommunityDragon / ARAM Mayhem dataset credits live in [docs/windows.md](./docs/windows.md). To self-host the optional Axum + SQLite meta backend, see [docs/meta-server.md](./docs/meta-server.md).

</details>

---

<p align="center">
  <a href="./ARCHITECTURE.md">Architecture</a> &nbsp;·&nbsp;
  <a href="./DESIGN.md">Design System</a> &nbsp;·&nbsp;
  <a href="./docs/windows.md">Windows Guide</a> &nbsp;·&nbsp;
  <a href="./CONTRIBUTING.md">Contribute</a> &nbsp;·&nbsp;
  <a href="https://github.com/xKrysti4n/diff/issues/new/choose">Issues</a>
</p>

<p align="center">
  <sub><a href="./LICENSE">MIT License</a> © <a href="https://github.com/xKrysti4n">xKrysti4n</a> · diff is an unofficial project and is not endorsed by Riot Games. League of Legends and Riot Games are trademarks of Riot Games, Inc.</sub>
</p>
