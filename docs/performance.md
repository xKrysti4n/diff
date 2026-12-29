# Performance budgets

These targets apply to release builds on a fixed test machine. Measure the sum of private working sets across all active diff processes. Report graphics memory separately.

| Scenario | Target |
|---|---:|
| Desktop idle after 60 seconds | < 100 MB |
| Browsing builds | < 150 MB |
| In game with the desktop closed, service and HUD combined | < 50 MB |
| Idle CPU after 60 seconds | < 0.5% |
| Warm launch to an interactive Tier List with local data | < 500 ms |
| Local input to visible response, p95 | < 16 ms |
| Animation at 120 Hz | 8.33 ms per frame |

## Reproducible sampling

1. Record the commit, OS, CPU, GPU, driver, DPI, resolution and fixture. Use `cargo build-bundle`. Start one release bundle. Keep the same cache and overlay state for each comparison.
2. Set the window to 1360×860 and let the catalog settle. Sample service only, Tier List, Ahri builds and a match with the UI closed and a 1920×1080 HUD. Use a separate CSV for each scenario.
3. Collect at least five trials. Sum `PrivateWorkingSetMiB` per sample across process IDs and report median, p95 and peak. Flag incomplete samples. Convert units before comparing MiB with decimal MB. Working Set includes shared pages. Private Bytes measures private committed memory.
4. CPU is normalized to the whole machine. The first observation for each process has no CPU delta. Measure collector overhead separately for small differences.

```powershell
New-Item -ItemType Directory -Force dist | Out-Null
./scripts/measure-processes.ps1 -Seconds 60 -Interval 2 -PathContains 'target\release' |
    Export-Csv dist/tierlist-01.csv -NoTypeInformation -Encoding UTF8

# Multi-trial isolated scenario sweep (service, overlay hidden/visible, desktop views, open/close stability)
./scripts/profile-scenarios.ps1 -Trials 5 -OutCsv dist/profile-summary.csv
```

The [sampler](../scripts/measure-processes.ps1) records CPU %, Working Set, Private Working Set, Private Bytes, thread count, handle count, and Windows GPU process memory/utilization counters. [profile-scenarios.ps1](../scripts/profile-scenarios.ps1) launches isolated release instances using dedicated pipe and mutex names so benchmarks do not interfere with a running user installation.

## Interactive workloads

Measure cold and warm starts separately and report median time to the first interactive list. Repeat scrolling, mode changes, Board/Table switching and opening a build and returning 20 times. Check peak memory and the return to idle. Compare the same replay segment with the HUD hidden and visible. Record median FPS and p95 frame time.

## Microbenchmarks

Run `cargo bench --locked -p diff-core --bench augment_ranking -- --save-baseline before` on an idle machine. Repeat with `--baseline before` after the change. Keep the fixture constant and compare the no-champion and Ahri cases separately. Additional Criterion suites cover draft scoring, perceptual dHash matching, build/tier list queries (`core_benchmarks`), IPC framing/codec (`ipc_serialization`), and Bayer 4x4 scenery generation (`image_processing`). Use end-to-end workloads to assess impact on desktop latency.
