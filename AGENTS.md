# Working on diff

Write repository documentation in English. Describe ownership, invariants and acceptance criteria. Keep implementation status in issues or release notes. Do not copy a progress report into an architecture guide.

## Before editing

Read [Architecture](ARCHITECTURE.md) and inspect `git status --short`, including untracked files. Preserve unrelated edits. Use the root Cargo workspace and pinned Rust toolchain on Windows x64. Inspect callers and tests before changing a shared contract.

## Choose the owner

- Put desktop views in `apps/diff-desktop/src/views`. Follow [Design](DESIGN.md), reuse `diff-ui` components and keep I/O off the GPUI render path. Split large views by interaction or tab.
- Make `diff-service` the sole production owner of application state, League connections, tray actions and overlay lifetime. Route UI operations through `DesktopBackend`. Use isolated backends for tests.
- Keep scoring and data processing in `diff-core`. Model serialized data in `diff-types` and check all producers including `diff-server`. Extend [IPC](docs/ipc.md) across the client, service and tests together.
- Prefer workspace dependencies. Justify new production dependencies by function, build cost and Windows support. Put benchmark libraries in dev-dependencies.
- Use synthetic fixtures. Keep LCU credentials, Riot keys, raw match captures and identifying data out of source, logs and examples.

## Verify the change

1. Reproduce the issue or specify an observable success condition. Add a focused regression test. Run `cargo test-native` and `cargo lint-native` for shared changes. See [Testing](docs/testing.md).
2. Format touched Rust modules with `cargo fmt --all` or `rustfmt --edition 2024 path/to/module.rs`. Run `cargo fmt --all -- --check` (or `./scripts/check-format.ps1`). Do not add lint or formatting exemptions to bypass CI.
3. For UI work, check the relevant states, DPI and window sizes. For process or packaging work, follow the [release checks](docs/release.md). For hot paths, record a comparable [measurement](docs/performance.md).
4. Run `git diff --check` and review new files. Update the contract when ownership changes and the changelog for user-visible behavior. Report exactly what ran and what remains unverified. Publishing a release requires explicit authorization.
