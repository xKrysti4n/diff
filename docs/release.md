# Windows x64 delivery

## Build and package

Exit any running processes from the build directory. Install Inno Setup 6 with Polish language support. The [packager](../scripts/package.ps1) checks PATH, the per-user Programs directory and Program Files (x86) for ISCC.exe.

```powershell
cargo test-native
cargo lint-native
cargo build-bundle
./scripts/package.ps1 -Version 0.0.0-local
```

Use `-PortableOnly` to skip installer compilation and `-Sign` (with `DIFF_UPDATE_SIGNING_KEY` set) to generate and verify detached `<artifact>.sig` Ed25519 + SHA-256 signatures using `diff-sign.exe`. Use `diff-sign check-key` to verify that `DIFF_UPDATE_SIGNING_KEY` matches the embedded trusted public key before publishing. The script checks `install.ps1` parity with `site/install.ps1`, [installer entries](../installer/diff.iss), nonempty binaries and ZIP entry names and lengths. The package label is independent of the embedded Cargo version.

## Release requirements

- Match the workspace version, lockfile, installer version, changelog and tag. Build from a clean checkout of the tested commit.
- Verify the signed update against a trusted public key before installation or extraction. Reject a missing, empty, oversized, or invalid signature without modifying installed files. Both `diff-desktop` and the PowerShell bootstrap installer ([install.ps1](../install.ps1) / [site/install.ps1](../site/install.ps1)) verify the Ed25519 signature over `diff-release-v1\n<file>\n<size>\n<sha256>\n` against the pinned public key using in-process cryptography without trusting any unverified downloaded binary. Optional Windows Authenticode signing (EV/OV certificate via `signtool` / Azure Trusted Signing) can be layered on top in the release workflow when certificate infrastructure is configured.
- Keep `DIFF_UPDATE_SIGNING_KEY` restricted to trusted release jobs. An unset or blank `DIFF_UPDATE_PUBLIC_KEY` falls back to the embedded default public key; rotate keys by setting both `DIFF_UPDATE_SIGNING_KEY` and `DIFF_UPDATE_PUBLIC_KEY` together and updating the pinned key in `updater.rs` and `install.ps1`.
- In an isolated Windows profile, test installation (including paths with spaces and Unicode characters), shortcuts, tray behavior, upgrade over running processes, rollback on failed updates, and uninstall. The default directory is `%LOCALAPPDATA%\Programs\diff`.
- Extract the portable archive into an empty path containing spaces. Verify executable paths, connection and [lifecycle scenarios](testing.md).
- Upgrade from a supported earlier build with the tray running. Preserve settings and favorites. Test rollback with a matching bundle and a backup of the configuration.

## Publishing

The [release workflow](../.github/workflows/release.yml) publishes on a pushed `vX.Y.Z` tag or manual dispatch. Treat both as publication actions. Require passing CI, verified update signatures and installation evidence for the same commit before publishing. If a check fails, withhold the release. For recovery, stop all three processes and restore a matching bundle.
