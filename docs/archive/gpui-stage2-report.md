# Desktop view measurements

Test configuration — AMD Ryzen 7 5700X, Radeon RX 6800, Windows 11 build 26300, 96 DPI, Rust 1.101.0 MSVC. Measurements cover the release desktop executable.

| View | Window | Private working set | Working set | Private bytes |
|---|---:|---:|---:|---:|
| Settings | 1360×860 | 29.5 MB | 70.9 MB | 59.6 MB |
| Draft | 1360×860 | 38.4 MB | 81.0 MB | 72.2 MB |
| Champion, Ahri / Ionia | 1360×860 | 38.9 MB | 81.4 MB | 75.3 MB |
| Augments, in-game roll | 1360×860 | 43.8 MB | 86.7 MB | 76.4 MB |
| Champion with side valleys | 1600×900 | 49.1 MB | 91.6 MB | 88.5 MB |
| Tier List Board | 1360×860 | 51.6 MB | 94.1 MB | 84.1 MB |
| Tauri and WebView2 reference | 1360×860 | 93.7–136.6 MB | — | 545.1 MB |

## Coverage

All 13 desktop tests passed, including seven Tier List tests and the six cases below. The workspace check and release build passed.

- `stage2_1_champion_open_from_tierlist_and_return`
- `stage2_1_runeterra_regions_and_bayer_dithering`
- `stage2_2_draft_engine_fixtures_and_mock_lifecycle`
- `stage2_3_augments_search_detected_roll_and_disconnect_clear`
- `stage2_4_settings_config_persistence_and_status`
- `stage2_5_command_palette_and_shortcuts_model`

Screenshots covered all views at 1360×860 and Champion at 1600×900. Review included the 52 px title bar, 48 px lower bar, 136 px masthead, pinned champions, keyboard palette and dialogs. The build view used a 222 px hero, 13 regional scenes, interactive rune and shard selection, item paths, skill order and four tabs.

Draft checks included team rails, bans, probability and damage breakdown, six recommendations, the champion dock and three-column build sheet. Augment checks included search, rarity, the three detected cards and disconnect cleanup. Settings checks covered imports, shortcuts, cache refresh, endpoints, overlay controls, fixture replay and persistence.

Review identified contrast issues on the Ionia badge and Spells button, event subscription ordering and synthetic roll ID mapping. These were corrected before the final comparison.
