<p align="center">
  <a href="https://getdiff.pages.dev/">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="./site/og-image.png">
      <source media="(prefers-color-scheme: dark)" srcset="./.github/art/night.gif">
      <img src="./.github/art/morning.gif" width="100%" alt="diff — Your League companion. A lone traveler looks out over Patyna Valley.">
    </picture>
  </a>
</p>

<p align="center">
  <strong>diff</strong> is a free, open-source League of Legends companion for Windows x64.<br>
  Compare picks, send your build to the client and hold <kbd>Tab</kbd> for your next buy.
</p>

<p align="center">
  <a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe"><strong>Download for Windows</strong></a> &nbsp; · &nbsp;
  <a href="https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip">Portable ZIP</a> &nbsp; · &nbsp;
  <a href="https://getdiff.pages.dev/#draft">Try the demo</a> &nbsp; · &nbsp;
  <a href="./docs/windows.md">Windows guide</a>
</p>

## You're last pick

Your team has Aatrox and Viego, and your bot laner is hovering Jinx. You're mid against Sylas. Compare picks in **Draft** to see how each one changes your team's damage split, then open **Builds** to check the matchup. Adjust your rune page, swap Flash between D and F, and sync runes, spells and items in one click.

[![Draft in diff, with Ahri selected against Sylas, a team damage breakdown and a customizable build](./.github/art/draft.png)](./.github/art/draft.png)

<p align="center">
  <a href="./.github/art/tierlist.png">Tier list</a> &nbsp; · &nbsp;
  <a href="./.github/art/champion.png">Champion builds</a> &nbsp; · &nbsp;
  <a href="./.github/art/augments.png">ARAM Mayhem augments</a>
</p>

## Hold Tab

Close the desktop window once the match starts. The overlay stays connected. Hold <kbd>Tab</kbd> for your item path and skill order, or pin it with <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd>.

<a href="https://getdiff.pages.dev/#hud">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="./.github/art/tab.webp">
    <img src="./.github/art/tab.gif" width="100%" alt="Illustrated HUD demo showing Ahri's item path and skill priority while Tab is held">
  </picture>
</a>

Playing **ARAM Mayhem**? Compare the three augments on offer. Use <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> to move recommendations onto or above the cards. [Try a roll in your browser](https://getdiff.pages.dev/#mayhem).

## Get started

1. Run the [installer](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe) or extract the [portable ZIP](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip) and launch `diff.exe`.
2. In League, set **Video → Window Mode → Borderless** so Windows can draw the HUD.
3. Open diff and press <kbd>Ctrl</kbd> + <kbd>K</kbd> to find a champion. Switch between Ranked Solo/Duo, ARAM, ARAM Mayhem and Arena.

<details>
<summary><strong>Install with PowerShell or Scoop</strong></summary>

The [PowerShell installer](./install.ps1) installs diff for your user account and adds the `diff-app` command.

```powershell
irm https://getdiff.pages.dev/install | iex
```

With Scoop, add the project bucket once and install the manifest.

```powershell
scoop bucket add diff https://github.com/xKrysti4n/diff
scoop install diff
```

See the [Windows guide](./docs/windows.md) for all hotkeys, updates and local files.

</details>

## How it works

The Rust workspace ships three executables together. [diff-service](./apps/diff-service/src) owns the League connection, the tray and the lifetime of the other processes. The [GPUI desktop](./apps/diff-desktop/src) and [Direct3D 11 overlay](./crates/diff-overlay/src) connect over separate named pipes. Exit from the tray to stop all three.

<details>
<summary><strong>Build from source on Windows x64</strong></summary>

Install rustup, Visual Studio Build Tools with **Desktop development with C++**, and the Windows SDK. Run these commands from the repository root using the [pinned toolchain](./rust-toolchain.toml).

```powershell
rustup component add rustfmt clippy
cargo build-bundle
.\target\release\diff-desktop.exe
```

Keep `diff-desktop.exe`, `diff-service.exe` and `diff-overlay.exe` in the same folder. The desktop starts the service automatically.

[Development](./docs/development.md) · [Testing](./docs/testing.md) · [Self-host the meta server](./docs/meta-server.md)

</details>

[Architecture](./ARCHITECTURE.md) · [Design](./DESIGN.md) · [Contributing](./CONTRIBUTING.md) · [Report an issue](https://github.com/xKrysti4n/diff/issues/new/choose) · [Releases](https://github.com/xKrysti4n/diff/releases)

---

<p align="center">
  <sub>Visit <a href="https://getdiff.pages.dev/">Patyna Valley</a> after dark. Click the sky three times.</sub>
</p>

<sub><a href="./LICENSE">MIT license</a> · <a href="./docs/windows.md#data-sources">Data and asset credits</a> · diff is an unofficial project and is not endorsed by Riot Games. League of Legends and Riot Games are trademarks of Riot Games, Inc.</sub>
