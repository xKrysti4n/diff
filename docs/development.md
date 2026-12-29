# Windows development

Use Windows x64, rustup, Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. The workspace selects the [Rust toolchain](../rust-toolchain.toml). Run commands in PowerShell from the repository root.

```powershell
rustup component add clippy rustfmt
cargo check-native
cargo build --locked -p diff-service -p diff-overlay
cargo run --locked -p diff-desktop
```

Keep the service and overlay next to the desktop in the same profile. Exit through the tray before switching profiles so the desktop connects to the intended service.

## Diagnostics

- Set `$env:RUST_LOG = "diff_service=info,diff_desktop=debug"` before launch. Run the service in its own terminal to inspect logs.
- Set `$env:DIFF_IN_PROCESS = "1"` for isolated backend diagnostics. Clear it with `Remove-Item Env:DIFF_IN_PROCESS` before testing the production topology.
- Use `$env:DIFF_WINDOW_SIZE = "1360x860"` for repeatable screenshots.
- Use `cargo tree -d` to find duplicated dependencies and `cargo tree -i name@version` to identify their consumers.

## Rust tooling

[Workspace aliases](../.cargo/config.toml) cover checks, tests, linting and release builds. Install the two command-line extensions once per developer machine.

```powershell
cargo install --locked cargo-nextest cargo-deny
cargo nextest run --locked --workspace
cargo deny check advisories sources
cargo bench --locked -p diff-core --bench augment_ranking
cargo bench --locked -p diff-core --bench core_benchmarks
cargo bench --locked -p diff-ipc --bench ipc_serialization
cargo bench --locked -p diff-graphics --bench image_processing
```

- Install the .NET 8 SDK and `dotnet tool install -g vpk --version 1.2.161` to build Velopack release packages with `scripts/package.ps1` (or set `$env:VPK_EXE`). Run `scripts/test-installer.ps1` after `cargo build-bundle` to verify the bootstrap helpers, Ed25519 verification, latest.json generation and the `diff` shim; see [release](release.md).
- [cargo-nextest](https://nexte.st/docs/running/) isolates test cases. Keep `cargo test-native` for doctests and the full CI path.
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/) enforces [deny.toml](../deny.toml) for security advisories and allowed dependency sources. Inspect any affected dependency path before changing versions.
- [Criterion](https://bheisler.github.io/criterion.rs/book/) benchmarks cover augment ranking, draft recommendation scoring, perceptual dHash matching, champion build/tier list queries, IPC codec round trips, and Bayer 4x4 image processing using deterministic fixtures. Fixture creation and network I/O stay outside measured loops.

## Testing installers and updates locally

Build the release bundle, pack artifacts with a local `vpk` tool path (or install `vpk 1.2.161` globally), and exercise the scripts without publishing:

```powershell
$env:VPK_EXE = "$env:TEMP\vpk\vpk.exe" # only when vpk is not on PATH
cargo build-bundle
./scripts/test-installer.ps1
./scripts/package.ps1 -Version 0.0.2-test
./scripts/generate-winget-manifest.ps1 -Version 0.0.2-test -InstallerPath dist/velopack/diff-companion-win-Setup.exe -OutputDir dist/winget
winget validate --manifest dist/winget/x/xKrysti4n/diff/0.0.2-test
```

`install.ps1` accepts a diagnostic `DIFF_RELEASE_BASE_URL` (for example a local `python -m http.server` serving a release layout with `latest/download/latest.json` and `download/v<version>/...`). Velopack update checks accept `DIFF_VELOPACK_FEED_BASE` and `DIFF_VELOPACK_DOWNLOAD_BASE` overrides; sign local test feeds/artifacts with a test Ed25519 key and build with `DIFF_UPDATE_PUBLIC_KEY` set to its public key so the pinned-key verification path is exercised. Use an isolated Windows profile or Windows Sandbox for full install/migration/uninstall/update tests so the developer's own installation is untouched.

See [testing](testing.md) and [performance](performance.md).
