# Verification

| Scope | Command |
|---|---|
| Domain and server | `cargo test --locked -p diff-types -p diff-core -p diff-server` |
| Frames and lifecycle | `cargo test --locked -p diff-ipc -p diff-service` |
| Views and navigation | `cargo test --locked -p diff-desktop --test tierlist_tests --test stage2_tests` |
| Native suite | `cargo test-native` and `cargo lint-native` |
| Type checking | `cargo check-native` |
| Formatting | `cargo fmt --all -- --check` or `./scripts/check-format.ps1` |
| Homepage and README | `python scripts/test-site.py` with Chrome and the Python `playwright` package installed |
| Advisories and sources | `cargo deny check advisories sources` |
| Installer and release scripts | `./scripts/test-installer.ps1` (after `cargo build-bundle`; checks Ed25519 verification, manifests and shim) |
| Release packaging | `./scripts/package.ps1 -Version 0.0.1-local` (needs Inno Setup 6 and `vpk 1.2.161`; then `winget validate` on `dist/winget`) |

[Windows CI](../.github/workflows/ci.yml) runs on pull requests, pushes to main and manual dispatch. Formatting diffs, security advisories and Clippy warnings (`-D warnings`) fail the build.

The homepage test intercepts browser requests and serves local assets with the Pages content security policy. It checks the desktop and mobile layouts, keyboard and touch interactions, local README links and download destinations. Downloads must stay available when release metadata is unavailable. The test does not contact League, run an installer or publish to Pages.

## End-to-end scenarios

1. **Launch** the three-binary bundle. Confirm the connection in logs and a single service process. Close and reopen the window. Verify saved navigation.
2. **Tier List** Open the same champion from Board and Table. Check mode and role, visit the applicable build tabs, then return and verify filters and scroll position.
3. **Draft** Simulate picks, bans and team changes. Disconnect and verify stale recommendations disappear. Use mocks without writing to a live client.
4. **Match** Test both values of `close_ui_in_game`. Restore the window manually during play. Check that the end of the match never opens a duplicate. Verify HUD continuity and tray exit.
5. **Failure** Test missing and incompatible service binaries, broken pipes, recovery after service restart and cancellation of pending requests. Exercise the isolated diagnostic backend separately.
6. **Delivery** Follow [release checks](release.md). Record the build, scenario, result and skipped checks.

Use [Design](../DESIGN.md) to review focus, visual states and scaling separately from the Rust tests.
