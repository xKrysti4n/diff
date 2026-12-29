# Tier List measurements

Test configuration — AMD Ryzen 7 5700X, Radeon RX 6800, Windows 11 build 26300, 96 DPI, Rust 1.101.0 MSVC, VS 2022 and SDK 10.0.26100.0. Reference commit `aa7e30d`. The test used GPUI and gpui_platform_windows 0.3.0 with gpui-base, gpui-component and gpui-kit-assets 1.1.0. Direct use of the Windows platform avoided a web platform dependency conflict with egui.

## Release measurements

1360×860, 100% scaling, patch 16.24.1, `DIFF_SCENE_HOUR=13.5`. The reference included eight processes. The GPUI measurement covered one process. Memory medians used five trials.

| Metric | Tauri and WebView2 | GPUI Board | GPUI Table |
|---|---:|---:|---:|
| Private working set | 93.7 MB, up to 136.6 MB after 4.5 s | 50.5 MB | 34.0 MB |
| Private bytes | 545.1 MB, range 519.5–560.4 MB | 83.1 MB | 67.1 MB |
| Working set | 297.2 MB, up to 521.8 MB | 91.5 MB | 75.7 MB |
| Icon cache, CPU / GPU | Browser-managed | 2.3 / 3.0 MB, 65 icons | 1.3 / 1.7 MB, 37 icons |

Idle CPU was 0.000–0.033%. The 359-entry GPUI list became interactive 298 ms after view creation and 524 ms after process launch. The reference window appeared after 30–49 ms before web content initialization. These timings measure different events.

## Rendering and checks

The cached 4×4 Bayer panorama took 1.35 ms to generate at 896×144. A 336×1080 side valley took 3.38 ms at window widths of at least 1400 px. Both used 2× nearest-neighbor expansion. A cached image used one textured D3D11 quad without repeated CPU rasterization. Icon budgets were 16 MB CPU and 24 MB GPU.

Visual checks covered Board at 1040×680, 1360×860 and 1600×900, plus Table at 1360×860. Day and night inputs were 13.5 and 23.0. The sample covered 100% scaling only.

All seven desktop tests passed. They covered deterministic ranking, normalized search and sorting, stale requests and retry, Escape and navigation, LRU eviction and image release, panorama reuse, and provider parity across four modes.
