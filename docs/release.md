# Windows x64 delivery

## Build and package

Exit any running processes from the build directory. Install Inno Setup 6 with Polish language support (used only for legacy transition artifacts) and the .NET 8 SDK with the pinned Velopack CLI:

```powershell
dotnet tool install -g vpk --version 1.2.161
cargo test-native
cargo lint-native
cargo build-bundle
./scripts/test-installer.ps1
./scripts/package.ps1 -Version 0.1.0-local
```

The [packager](../scripts/package.ps1) locates `vpk.exe` from `PATH`, `%USERPROFILE%\.dotnet\tools`, or `$env:VPK_EXE`. It checks `install.ps1` parity with [site/install.ps1](../site/install.ps1), [installer entries](../installer/diff.iss), nonempty binaries and ZIP entry names and lengths. The package label is independent of the embedded Cargo version, but the release version must match the workspace version and tag.

Outputs:

- `dist/velopack/diff-companion-win-Setup.exe` — one-click Velopack installer (per-user, signed when `-Sign` is used).
- `dist/velopack/diff-companion-win-Portable.zip` — self-updating portable bundle (extract and run `diff.exe`).
- `dist/velopack/releases.win.json` (+ `.sig` when signed) — cumulative Velopack update feed; full and delta `.nupkg` files live next to it (and on older release tags for delta chains).
- `dist/latest.json` — public release metadata consumed by `install.ps1` and the website.
- `dist/diff-<version>-setup.exe` and `dist/diff-<version>-windows-x86_64-portable.zip` — legacy Inno/portable transition artifacts for pre-Velopack clients.

Use `-PortableOnly` to skip legacy Inno Setup compilation and `-Sign` (with `DIFF_UPDATE_SIGNING_KEY` set) to generate and verify detached `<artifact>.sig` Ed25519 + SHA-256 signatures using `diff-sign.exe` for the Velopack setup, portable archive, update feed, and legacy artifacts. Use `diff-sign check-key` to verify that `DIFF_UPDATE_SIGNING_KEY` matches the embedded trusted public key before publishing. The Velopack client verifies `releases.win.json` against that key before parsing, and Velopack verifies every package's size and SHA-256 against the signed feed.

### Optional Authenticode signing

Velopack signs application binaries, `Setup.exe`, and the portable package during `vpk pack`. Provide either:

- Azure Artifact Signing: set `DIFF_AZURE_SIGNING_ENDPOINT`, `DIFF_AZURE_SIGNING_ACCOUNT`, `DIFF_AZURE_SIGNING_PROFILE`, or pass `-AzureTrustedSignFile <metadata.json>`; in the release workflow also configure the `AZURE_CREDENTIALS` secret so `azure/login` authenticates `DefaultAzureCredential`.
- `signtool.exe`: set `DIFF_SIGN_PARAMS` (or `-SignParams`) with the parameters minus the `sign` verb.

Authenticode signing is independent from and layered on top of the Ed25519 release signatures. Unsigned builds still work for local verification but trigger SmartScreen/Defender warnings.

### Winget and Scoop manifests

Generate and validate a Winget manifest from the built Velopack setup:

```powershell
./scripts/generate-winget-manifest.ps1 -Version 0.1.0-local -InstallerPath dist/velopack/diff-companion-win-Setup.exe -OutputDir dist/winget
winget validate --manifest dist/winget/x/xKrysti4n/diff/0.1.0-local
```

The first Winget submission requires a fork/PR to `microsoft/winget-pkgs` (for example `wingetcreate submit <manifest-dir> -t <token>`). Subsequent releases can be submitted with the optional release-workflow step when the `WINGET_GITHUB_TOKEN` secret is configured; locally use `./scripts/publish-winget.ps1 -Version <version> -InstallerUrl <url>`. The Scoop manifest lives at [bucket/diff.json](../bucket/diff.json) and uses `checkver`/`autoupdate` against the signed legacy portable ZIP and its `.sig` digest (`scoop bucket add diff https://github.com/xKrysti4n/diff`; `scoop install diff`).

## Release requirements

- Match the workspace version, lockfile, installer version, changelog and tag. Build from a clean checkout of the tested commit.
- Verify the signed update against a trusted public key before installation or extraction. Reject a missing, empty, oversized, or invalid signature without modifying installed files. Both `diff-desktop` and the PowerShell bootstrap installer ([install.ps1](../install.ps1) / [site/install.ps1](../site/install.ps1)) verify the Ed25519 signature over `diff-release-v1\n<file>\n<size>\n<sha256>\n` against the pinned public key using in-process cryptography without trusting any unverified downloaded binary. The Velopack update source verifies the same envelope over `releases.<channel>.json`, and Velopack verifies each package's size and SHA-256 before applying it.
- Keep `DIFF_UPDATE_SIGNING_KEY` restricted to trusted release jobs. An unset or blank `DIFF_UPDATE_PUBLIC_KEY` falls back to the embedded default public key; rotate keys by setting both `DIFF_UPDATE_SIGNING_KEY` and `DIFF_UPDATE_PUBLIC_KEY` together and updating the pinned key in `updater.rs`, `diff-sign`, and `install.ps1`.
- In an isolated Windows profile, test installation (including paths with spaces and Unicode characters), shortcuts, tray behavior, upgrade over running processes, rollback on failed updates, and uninstall. The Velopack default directory is `%LOCALAPPDATA%\diff-companion`; legacy Inno installs at `%LOCALAPPDATA%\Programs\diff` are migrated by `install.ps1`. User settings stay in `%LOCALAPPDATA%\diff` and survive updates and normal uninstall (unless `-Uninstall -Purge` is used).
- Test `install.ps1 -Check`, `-Update`, `-Uninstall`, `-Purge`, `-Quiet`, `-NoColor`, and the generated `diff-app`/`diff.cmd` shim (`diff-app`, `diff-app update`, `diff-app uninstall`, `diff-app version`). Verify that an update triggered during `ChampSelect`/`InGame` is deferred until the match ends.
- Extract the portable archive into an empty path containing spaces. Verify executable paths, connection and [lifecycle scenarios](testing.md).
- Upgrade from a supported earlier build with the tray running. Preserve settings and favorites. Test rollback with a matching bundle and a backup of the configuration.
- For Velopack updates, test a full download and a delta chain from the previous release; verify a tampered `releases.win.json` or mismatched `.sig` is rejected before installation.

## Publishing

The [release workflow](../.github/workflows/release.yml) publishes on a pushed `vX.Y.Z` tag or manual dispatch. It installs .NET 8 SDK + `vpk 1.2.161`, fetches the previous Velopack release for delta generation, runs `package.ps1 -Sign`, verifies the signed Velopack setup and feed with `install.ps1`, validates `latest.json` and the Winget manifest, and uploads the Velopack and legacy transition assets together with `latest.json`. Treat both tag push and manual dispatch as publication actions. Require passing CI, verified update signatures and installation evidence for the same commit before publishing. If a check fails, withhold the release. For recovery, stop all three processes and restore a matching bundle.
