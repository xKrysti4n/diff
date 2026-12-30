# Contributing to diff

Start with a moment in the game. What did you need to see or do, and what got in the way? [Report a bug or suggest a change](https://github.com/xKrysti4n/diff/issues/new/choose) with a short example. Remove player names, account IDs, paths containing usernames and credentials. Use synthetic data for reproductions.

## Choose a starting point

| Change | Owner | What to check |
| --- | --- | --- |
| Champion page or command palette | [Desktop views](apps/diff-desktop/src/views) | Check empty and populated states, keyboard navigation, window sizes and DPI against the [design system](DESIGN.md). |
| Draft recommendation | [Core](crates/diff-core/src) | Pin the expected result with a small synthetic draft, including missing data. |
| Tray or game transition | [Service](apps/diff-service/src) | Close the desktop, keep the HUD alive and check that restoring the window creates a single instance. |
| HUD interaction | [Overlay](crates/diff-overlay/src) | Check hidden, pinned and click-through states in Borderless mode. |

Read the [architecture](ARCHITECTURE.md) before changing ownership. Keep the desktop behind `DesktopBackend`. For [protocol changes](docs/ipc.md), update both endpoints and their tests together.

## Run locally

Follow [Windows setup](docs/development.md). Run from the workspace root with the pinned Rust toolchain.

```powershell
cargo fmt --all -- --check
cargo test-native
cargo lint-native
git diff --check
```

For documentation changes, check the links and render any new artwork at narrow and wide widths. For code, include a regression test and follow the [testing guide](docs/testing.md). Include comparable [measurements](docs/performance.md) for hot paths.

## Open a pull request

Describe how to reproduce the original behavior and how to verify the change. List what you ran and anything you could not check. Update the [changelog](CHANGELOG.md) for user-visible changes. Keep raw match captures, LCU credentials and Riot keys out of commits, screenshots and logs.
