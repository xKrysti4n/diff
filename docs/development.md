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

- [cargo-nextest](https://nexte.st/docs/running/) isolates test cases. Keep `cargo test-native` for doctests and the full CI path.
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/) enforces [deny.toml](../deny.toml) for security advisories and allowed dependency sources. Inspect any affected dependency path before changing versions.
- [Criterion](https://bheisler.github.io/criterion.rs/book/) benchmarks cover augment ranking, draft recommendation scoring, perceptual dHash matching, champion build/tier list queries, IPC codec round trips, and Bayer 4x4 image processing using deterministic fixtures. Fixture creation and network I/O stay outside measured loops.

See [testing](testing.md) and [performance](performance.md).
