# Native desktop acceptance criteria

Use this specification to review a Windows x64 release. Record results with the build under test. The [system architecture](ARCHITECTURE.md) defines process ownership and [Design](DESIGN.md) defines visual behavior.

## Platform and data

- Build the Rust 2024 workspace with the pinned MSVC toolchain and Windows SDK. Check that the GPUI libraries resolve compatible types. Ship embedded fonts, icons and native graphics assets.
- Keep catalog and network I/O off the render path. Show loading, offline, empty, retry and stale states. Drop late responses when a filter changes. Keep local preferences, favorites and saved navigation across supported upgrades.
- Use deterministic fixtures, a fixed patch and the same scene hour for comparisons. Never require a live League session to exercise navigation.

## Screen contracts

| Surface | Required behavior |
|---|---|
| Tier List | Board and virtualized Table share mode, rank and role filters. Support normalized search, deterministic ordering, three-state sorting, counters and keyboard dismissal. Preserve filters and scroll when returning from a champion. |
| Champion | Carry champion, mode and role through navigation. Show regional artwork, KPIs, recommended and alternate builds, runes, shards, item routes, levels 1–18, matchups and augment recommendations. Check favorites and explicit rune and spell imports. |
| Draft | Keep both teams, lanes and bans visible. Update recommendations, win estimate and damage profile as picks change. Cover bench selection, build sheet, spells and item explorer. Clear stale state on disconnect. |
| Augments | Support champion selection, rarity filtering, search and three detected choices. Associate each recommendation with the correct icon and clear the roll on disconnect. |
| Settings | Persist default queue, import preferences, hotkeys and HUD behavior. Expose connection status, cache refresh, endpoint selection, mock scenarios and fixture replay. |
| Shell | Check command palette, pinned champions, keyboard navigation, dialogs, feedback, toasts and window controls. Return focus to the originating control. |

## Rendering

Use a byte-bounded LRU with separate CPU and GPU budgets. Load visible icons with limited overscan and release evicted textures. Cache the panorama by scene inputs and isolate widescreen decoration from content layout. Check day and night, Board and Table, clipping and tooltip placement across the [DPI matrix](DESIGN.md).

## Process and delivery checks

- Confirm a single service instance, version negotiation, reconnect, independent overlay lifetime, tray exit and restoration of automatically closed windows. Test restarts during a match.
- Compare all scenarios against the [performance budgets](docs/performance.md). Report CPU and GPU allocations independently.
- Verify a clean build, native tests, formatting, Clippy, installer and portable archive. Rehearse installation, signed update rejection, rollback and uninstall in isolation. Follow the [release checklist](docs/release.md).
- Exercise launch, draft, gameplay and return to the desktop on the same candidate build. Keep the prior compatible bundle available for recovery.
