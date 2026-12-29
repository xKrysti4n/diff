# Production hardening and performance measurements (2026-12-29)

Recorded 2026-12-29 on AMD Ryzen 7 5700X (8C/16T), AMD Radeon RX 6800 (driver `32.0.21045.16010`), Windows 11 Pro Build 26300, 1920×1080 primary display, 96 DPI, Rust `1.101.0` MSVC (`x86_64-pc-windows-msvc`), release builds (`cargo build-bundle`), 5 trials per scenario via [profile-scenarios.ps1](../../scripts/profile-scenarios.ps1).

## Process resource comparison (5-trial median)

| Scenario | Before PWS (MiB) | After PWS (MiB) | After P95/Peak (MiB) | Before Private Bytes (MiB) | After Private Bytes (MiB) | Before GPU Ded (MiB) | After GPU Ded (MiB) | Before CPU (%) | After CPU (%) | Before Threads | After Threads |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Service only | 7.64 | 6.92 | 7.09 | 9.01 | 7.84 | 0.00 | 0.00 | 0.00 | 0.00 | 25 | 11 |
| Overlay hidden | 168.11 | 1.95 | 1.99 | 388.27 | 2.65 | 231.72 | 0.00 | 2.97 | 0.03 | 15 | 11 |
| Overlay pinned (visible 1920×1080) | — | 17.99 | 18.09 | — | 30.31 | — | 42.05 | — | 0.00 | — | 27 |
| In-game (service + overlay hidden) | 175.20 | 8.87 | 8.95 | 396.74 | 10.42 | 231.72 | 0.00 | 2.87 | 0.00 | 40 | 22 |
| In-game (service + overlay visible) | — | 25.12 | 25.38 | — | 38.41 | — | 42.05 | — | 0.00 | — | 38 |
| Tier List Board (desktop + service) | 59.22 | 62.45 | 64.66 | 93.37 | 96.91 | 36.55 | 36.55 | 0.03 | 0.18 | 79 | 46 |
| Tier List Table (desktop + service) | 43.35 | 43.65 | 45.24 | 78.82 | 77.96 | 36.55 | 36.55 | 0.06 | 0.03 | 80 | 46 |
| Champion Builds — Ahri | 45.50 | 46.01 | 46.34 | 81.18 | 80.45 | 37.55 | 37.55 | 0.09 | 0.03 | 80 | 46 |
| Draft | 68.50 | 67.13 | 69.19 | 118.85 | 112.97 | 48.62 | 46.61 | 0.03 | 0.06 | 82 | 46 |
| Augments | 57.35 | 57.26 | 58.82 | 96.23 | 95.62 | 39.56 | 39.56 | 0.03 | 0.09 | 81 | 46 |
| Settings | 35.07 | 35.67 | 35.94 | 66.82 | 66.48 | 31.52 | 31.52 | 0.06 | 0.03 | 69 | 43 |

Intermediate Experiment A (`wgpu` DX12 tuned with `MemoryHints::Manual(4..8 MiB)`, `PresentMode::Fifo`, redraw loop fixed):
- Hidden: `103.46 MiB` PWS, `203.99 MiB` Private Bytes, `0.00%` CPU.
- Pinned: `110.38 MiB` PWS, `212.66 MiB` Private Bytes.
- Because `D3D12CreateDevice` + `amdxc64.dll` (77.9 MiB) prevented meeting the `< 50 MB` combined in-game budget even when fully tuned, `diff-overlay` was moved to a native Direct3D 11 + DirectComposition `egui` renderer with lazy initialization and `IDXGIDevice3::Trim()`.

## Stability and startup

- **Warm startup to interactive Tier List (359 rows, 5 trials)**: `113, 121, 123, 126, 172 ms` — **median 123 ms**, peak 172 ms (budget `< 500 ms`).
- **Repeated desktop open/close (8 cycles against 1 persistent service)**:
  - Service before: `6.88 MiB` PWS, `372` handles, `11` threads.
  - Service after: `9.21 MiB` PWS, `367` handles, `10` threads (zero handle or thread leaks).

## Binary and package sizes

| Artifact | Before (MiB) | After (MiB) | Delta |
|---|---:|---:|---:|
| `diff-desktop.exe` | 37.69 | 37.67 | -0.02 MiB |
| `diff-service.exe` | 8.77 | 8.80 | +0.03 MiB |
| `diff-overlay.exe` | 14.47 | 8.24 | -6.23 MiB (-43.1%) |
| `diff-sign.exe` | 0.76 | 0.76 | 0.00 MiB |
| `diff-0.0.0-verify-setup.exe` | — | 14.59 | — |
| `diff-0.0.0-verify-windows-x86_64-portable.zip` | — | 19.39 | — |

## Criterion microbenchmarks

| Benchmark | Before | After | Change |
|---|---:|---:|---:|
| `augment_ranking/no_champion` | 9.29 µs | 3.64 µs | -60.5% (+153.3% throughput) |
| `augment_ranking/ahri` | 15.26 µs | 7.09 µs | -52.1% (+108.9% throughput) |
| `draft_scoring/analyze_ranked_mid` | — | 3.15 µs | new |
| `perceptual_hash/dhash_64_64x64` | — | 151.1 ns | new |
| `perceptual_hash/match_single_225_catalog` | — | 457.2 ns | new |
| `meta_queries/champion_build_ahri_ranked` | — | 2.54 µs | new |
| `meta_queries/tier_list_ranked_all` | — | 4.31 µs | new |
| `meta_queries/tier_list_ranked_mid` | — | 1.53 µs | new |
| `tierlist_derived/normalize_champion_names` | — | 1.66 µs | new |
| `tierlist_derived/filter_and_sort_tierlist` | — | 3.43 µs | new |
| `ipc_serialization/hud_payload_serialize` | — | 12.30 µs | new |
| `ipc_serialization/hud_payload_deserialize` | — | 23.32 µs | new |
| `ipc_serialization/ui_request_serialize` | — | 245.5 ns | new |
| `ipc_serialization/ui_tierlist_response_serialize` | — | 12.46 µs | new |
| `ipc_serialization/ui_tierlist_response_deserialize` | — | 25.22 µs | new |
| `image_processing/dither_hero_splash_ionia` | — | 5.84 ms | new |
| `image_processing/render_rift_panorama_noon` | — | 1.90 ms | new |
| `image_processing/render_region_valley_ionia` | — | 2.02 ms | new |
