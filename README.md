# diff

League of Legends companion app with tier lists, builds, draft analysis, augments, and a native DX12 in-game overlay.

## Install (Windows)

Run in PowerShell:

```powershell
irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex
```

This downloads the latest signed NSIS installer from GitHub Releases and installs `diff` for the current user (no admin rights required). Future updates are checked and downloaded automatically in the background.

Optional flags:

```powershell
# Install without launching immediately
$env:DIFF_NO_LAUNCH = "1"; irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex

# Install a specific release tag
$env:DIFF_VERSION = "v0.1.0"; irm https://raw.githubusercontent.com/xKrysti4n/diff/main/install.ps1 | iex
```

Or download the `*-setup.exe` installer manually from [GitHub Releases](https://github.com/xKrysti4n/diff/releases/latest).

## Releasing a new version

1. Bump the version in `apps/diff-app/src-tauri/tauri.conf.json` (and `Cargo.toml` / `apps/diff-app/package.json`).
2. Commit and push a matching tag:
   ```powershell
   git tag v0.1.1
   git push origin main --tags
   ```
3. The `.github/workflows/release.yml` workflow builds the Windows NSIS installer, signs it with `TAURI_SIGNING_PRIVATE_KEY`, and publishes `latest.json` to GitHub Releases so existing installs auto-update.
