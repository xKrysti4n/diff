# diff for Windows x64

## Install

Run the [Windows installer](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Setup.exe) or use the [PowerShell bootstrap](../install.ps1) to install for your account and add the `diff-app` command.

```powershell
irm https://getdiff.pages.dev/install | iex
```

Open League and set **Video → Window Mode → Borderless** so Windows can draw the HUD over the game.

### Portable builds, Scoop, updates and local files

- **Portable** — Extract the [ZIP](https://github.com/xKrysti4n/diff/releases/latest/download/diff-companion-win-Portable.zip) into one folder and run `diff.exe`. Exit from the tray before replacing files.
- **Scoop** — Run `scoop bucket add diff https://github.com/xKrysti4n/diff` followed by `scoop install diff`. Check the [bucket version](../bucket/diff.json) if you need the latest build.
- **PowerShell** — Use `diff-app version`, `diff-app update` or `diff-app uninstall`. PowerShell reserves `diff` for `Compare-Object`.
- **Updates** — Installed builds defer updates during champ select and matches. The bootstrap migrates older Inno Setup installs.
- **Files** — The installer uses `%LOCALAPPDATA%\diff-companion`. Settings, favorites and caches live separately in `%LOCALAPPDATA%\diff`.

## Hotkeys

| In game | Action |
| --- | --- |
| Hold <kbd>Tab</kbd> | Peek at the HUD |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> | Pin or unpin the HUD |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>L</kbd> | Switch between click-through and interactive mode |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>A</kbd> | Pin the HUD and focus augment search |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>P</kbd> | Move recommendations onto or above augment cards |

On the desktop, <kbd>Ctrl</kbd> + <kbd>K</kbd> opens the command palette. To stop everything, exit diff from the system tray.

## Data sources

Riot Data Dragon and CommunityDragon provide game assets and static data. ARAM Mayhem uses [czgreat/aramhex-data](https://github.com/czgreat/aramhex-data) (CC BY-NC 4.0) and Tencent game statistics. The desktop uses the hosted meta dataset by default and falls back to local data when entries are unavailable.

[Self-host the meta server](meta-server.md)
