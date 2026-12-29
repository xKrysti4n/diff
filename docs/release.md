# Windows x64 delivery

## Build and package

Exit any running processes from the build directory. Install Inno Setup 6 with Polish language support. The [packager](../scripts/package.ps1) checks PATH, the per-user Programs directory and Program Files (x86) for ISCC.exe.

```powershell
cargo test-native
cargo lint-native
cargo build-bundle
./scripts/package.ps1 -Version 0.0.0-local
```

Use `-PortableOnly` to skip installer compilation and `-Sign` (with `DIFF_UPDATE_SIGNING_KEY` set) to generate and verify detached `<artifact>.sig` Ed25519 + SHA-256 signatures using `diff-sign.exe`. The script checks `install.ps1` parity with `site/install.ps1`, [installer entries](../installer/diff.iss), nonempty binaries and ZIP entry names and lengths. The package label is independent of the embedded Cargo version.

## Release requirements

- Match the workspace version, lockfile, installer version, changelog and tag. Build from a clean checkout of the tested commit.
- Verify the signed update against a trusted public key before installation or extraction. Reject a missing or invalid signature without modifying installed files. Archive structure and byte counts alone cannot authenticate a download.
- In an isolated Windows profile, test installation, shortcuts, tray behavior and uninstall. The default directory is `%LOCALAPPDATA%\Programs\diff`.
- Extract the portable archive into an empty path containing spaces. Verify executable paths, connection and [lifecycle scenarios](testing.md).
- Upgrade from a supported earlier build with the tray running. Preserve settings and favorites. Test rollback with a matching bundle and a backup of the configuration.

## Publishing

The [release workflow](../.github/workflows/release.yml) publishes on a pushed `vX.Y.Z` tag or manual dispatch. Treat both as publication actions. Require passing CI, verified update signatures and installation evidence for the same commit before publishing. If a check fails, withhold the release. For recovery, stop all three processes and restore a matching bundle.
