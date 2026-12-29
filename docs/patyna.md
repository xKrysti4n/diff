# Patyna Tier List landscape

Implement a time-aware pixel landscape in the native GPUI Tier List. Preserve the existing board, table, filters, search, pins, keyboard shortcuts and navigation. The six effects below are individually required. The scope is the desktop landscape. Leave the in-game HUD, service, IPC, scoring and other views unchanged.

## 1. Watch the reference in T3 before editing

1. Read [Architecture](../ARCHITECTURE.md), [Design](../DESIGN.md) and the workspace instructions. Inspect `git status --short` and preserve unrelated edits.
2. Open **Patyna** in the originating T3 conversation. The full local mockup is also at `../diff-overlay-concepts/patyna-live.html` relative to the checkout. Resolve the absolute path and use T3 `html_preview`, then `html_render`. Watch it moving at normal size and in the enlarged landscape strip. Keep the local screenshot, embedded assets and user paths out of the repository and release bundle.
3. Open the self-contained [landscape reference](patyna-reference.html) the same way. It uses the same scene with a neutral placeholder for the list. Use it as the portable reference if the full mockup is unavailable. Record which reference you saw and any missing full-layout comparison. A still frame cannot establish timing.
4. Play a full 24 h cycle. Scrub to 06:40, 12:30, 18:50, 20:21 and 23:00. Hold each time with motion running. Use **Replay flock**, then watch the quiet interval. At night, pause motion and toggle each layer separately. Run **Run visual checks** in the portable file. Record where each effect is visible, the foreground occlusion and the quiet areas around the text.
5. Capture the existing native layout with synthetic data at the same times. Establish the release performance baseline before changing rendering. The HTML controls are inspection tools only. Never ship HTML, a screenshot, a video loop or a WebView as the live landscape.

## 2. Establish two independent clocks

Keep the scene in [diff-graphics](../crates/diff-graphics/src/rift_scene.rs). Inspect `atmosphere`, `CYCLE`, both BGRA renderers, `SceneCache::sync` and all callers, including Draft Deck. Isolate Patyna styling from shared artwork if needed. Keep presentation tokens in diff-ui and preserve text contrast across the entire day.

- **Civil time** drives the palette, sun, crescent, shadows, night intensity and window lights. Reuse `current_local_hour_and_next_tick_ms` and the existing minute refresh in [shell lifecycle](../apps/diff-desktop/src/shell/lifecycle.rs). Resample local time after resume and clock changes. Use `DIFF_SCENE_HOUR` in decimal hours for comparisons, for example `12.5` for 12:30. Keep fixed local transitions as in the reference. No location access is needed.
- **Elapsed motion time** drives movement independently of the selected minute. Inject seconds and a stable seed for tests. The same minute, time, seed, size and effect mask must reproduce the same frame. Keep geometry and random sequences stable across minutes and toggles. Skipped frames must never queue catch-up work.

Port the reference palette stops, smooth interpolation and anchored 4×4 Bayer pattern. Preserve the layered mountains, pines, crenellated towers, bridges, striped sun, crescent and shoreline. Keep the UI base `#0B1917`, surface `#152F29`, accent `#66E5B2`, secondary text `#A2BEB6` and primary text `#EFF7E9` stable while the landscape changes. The scene must remain legible behind the masthead without tinting data or controls.

## 3. Reproduce and test every layer

Use the 800×382 reference canvas as a composition guide. Scale coordinates to each native surface. Keep effects visible in the header when the side valleys are hidden. Times below are local. Motion seconds are independent of the wall clock.

| Layer | Required behavior | Evidence to collect |
|---|---|---|
| Clouds | Two depths drifting at about 0.76 and 1.55 reference pixels per second. Dim at night, wrap offscreen and pass behind the ridges. | At 12:30 compare 1 s and 11 s. Both depths move while ridges stay fixed. |
| Birds | Four staggered silhouettes with distinct wing phases and a gently curving path. Fade in and out during seconds 3–15 of a 46 s cycle. Require daylight and night intensity below 0.15. | At 12:30 compare 8 s and 10 s. Verify absence at 22 s and at 23:00. Show a complete crossing and a quiet interval. |
| Tower lights | Use permanent window positions, seeded thresholds, amber cores and a restrained halo. Stagger the rise from 18:42 to 20:57 and reverse it from 04:48 to 07:03. | Count lit windows at 18:40, 19:50, 21:00 and 23:00. Verify a partial state and reverse order at dawn. No synchronized blinking. |
| Stars | Anchor points in the sky. Modulate brightness at independent rates and phases with night intensity. Mask the moon and foreground. | At 23:00 compare 1 s and 3 s. Positions remain fixed. At 12:30 the layer contributes zero pixels. |
| Fireflies | Small yellow-green cores with soft falloff drift and pulse independently near the forest. Fade in above night intensity 0.08. Keep the open water and controls clear. | Compare dusk and 23:00 with motion running. Distinguish moving lights near the trees from stationary stars. Verify absence at noon. |
| Reflections | Mirror the ridge inside the tapering 18-row lake. Break up the reflection with horizontal ripples. Follow the projected sun or moon with short highlights that fade at the horizon. | Compare noon, sunset and night. At fixed time only water pixels may change when isolating this effect. Check both shores for spill. |

Add deterministic native tests that compare each layer enabled and disabled **after** clipping and composition. Check both positive and negative cases, midnight continuity, dawn, suspend/resume and clock jumps. Test stable terrain separately from lighting. Avoid a single whole-image checksum as the only evidence.

## 4. Integrate with GPUI and measure

Use [the masthead](../apps/diff-desktop/src/views/tierlist/controls.rs), [Tier List layout](../apps/diff-desktop/src/views/tierlist/mod.rs) and [shell](../apps/diff-desktop/src/shell/mod.rs). Keep scenery behind content and out of hit testing. Preserve the 896×144 header and 336×1080 side image cache contract covered by [tierlist_tests](../apps/diff-desktop/tests/tierlist_tests.rs). Crossing 1400 logical pixels must toggle valleys without rebuilding the header. Release superseded images through the existing window cleanup path.

Cache stable layers. Start near the reference cadence of 15 updates per second for small moving regions. Avoid rebuilding or uploading the whole scene per frame, I/O on the render path and repeated invalidation of the list. Bound pending work and discard stale results. Stop animation callbacks when hidden, minimized, off the Tier List or using reduced motion. In reduced motion retain a coherent still scene with local lighting. On return resync once and avoid duplicate timers.

- [ ] Check 1040×680, 1360×860, widths 1399 and 1400, and 1920×1080 at 100%, 125% and 150% scaling. Inspect pixel edges, seams, resizing, scrolling, focus, tooltips and Board/Table changes.
- [ ] Follow [performance sampling](performance.md) for five comparable release trials with motion enabled, paused and hidden. Compare CPU, private working set, GPU memory, frame time and input latency. Check idle CPU below 0.5%, desktop below 100 MB, p95 input below 16 ms and 8.33 ms per frame at 120 Hz. Optimize expensive layers individually if budgets fail. Keep all six effects.
- [ ] Save a baseline with `cargo bench --locked -p diff-graphics --bench image_processing -- --save-baseline before` and compare with `--baseline before`. Include the changed rendering path in the benchmark.
- [ ] Run `cargo test --locked -p diff-desktop --test tierlist_tests --test stage2_tests`, `cargo test-native`, `cargo lint-native`, `cargo fmt --all -- --check` and `git diff --check`. Follow [Testing](testing.md). Update the changelog for the shipped behavior.

## Handoff criteria

Provide matched native and reference frames at the five review times, short day and night motion clips or timed frame sequences, and a result for each row above. Include a narrow layout, a wide layout and reduced motion. Report actual commands, measurements, missing comparisons and deviations. Leave any missing or unverified effect open. Passing the HTML checks alone establishes only the reference behavior.
