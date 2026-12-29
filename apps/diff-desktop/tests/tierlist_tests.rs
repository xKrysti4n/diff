use std::time::Instant;

use diff_desktop::data::{
    CatalogIndex, ChampionSelectedEvent, EscapeAction, LocalCoreDataService, OpenMenu, SortDir,
    SortField, TierListDataService, TierListModel, ViewStyle, fmt_int, fmt_pct, normalize_query,
};
use diff_desktop::image_cache::SharedImageCache;
use diff_desktop::rift_scene::{
    PATYNA_DEFAULT_SEED, PatynaEffects, PatynaPreparedScene, SceneCache, atmosphere,
    patyna_window_level, render_rift_bgra, render_valley_bgra,
};
use diff_types::{
    ChampionId, ChampionSummary, GameMode, RankTier, Role, StaticCatalog, Tier, TierListEntry,
    TierListFilter,
};
use image::{Rgba, RgbaImage};

fn sample_catalog() -> CatalogIndex {
    let champs = vec![
        (103, "Ahri", "Ahri"),
        (145, "Kaisa", "Kai'Sa"),
        (64, "LeeSin", "Lee Sin"),
        (31, "Chogath", "Cho\u{2019}Gath"),
        (266, "Aatrox", "Aatrox"),
        (222, "Jinx", "Jinx"),
        (412, "Thresh", "Thresh"),
    ];
    let static_cat = StaticCatalog {
        catalog_version: 2,
        patch: "16.24.1".into(),
        champions: champs
            .into_iter()
            .map(|(id, key, name)| ChampionSummary {
                id: ChampionId(id),
                key: key.into(),
                name: name.into(),
                title: String::new(),
                tags: Vec::new(),
                icon_url: format!("https://example.invalid/{key}.png"),
            })
            .collect(),
        items: Vec::new(),
        runes: Vec::new(),
        summoner_spells: Vec::new(),
        augments: Vec::new(),
        recommended_runes: Vec::new(),
        role_play_rates: Vec::new(),
    };
    CatalogIndex::from_static(&static_cat)
}

fn entry(
    id: u32,
    role: Option<Role>,
    tier: Tier,
    wr: f32,
    pr: f32,
    br: f32,
    matches: u32,
) -> TierListEntry {
    TierListEntry {
        champion_id: ChampionId(id),
        role,
        tier,
        win_rate: wr,
        pick_rate: pr,
        ban_rate: br,
        matches,
        counters: vec![ChampionId(266)],
        trend: 0,
    }
}

#[test]
fn ranking_order_and_tie_breaking_match_tauri() {
    let catalog = sample_catalog();
    let mut model = TierListModel::default();
    let (seq, _) = model.begin_request();

    // Intentionally unsorted with exact WR ties inside S+ and S
    let raw = vec![
        entry(64, Some(Role::Jungle), Tier::S, 51.5, 10.0, 5.0, 20_000),
        entry(266, Some(Role::Top), Tier::SPlus, 52.8, 9.0, 11.0, 30_000),
        entry(103, Some(Role::Mid), Tier::SPlus, 52.8, 12.0, 8.0, 48_000),
        entry(145, Some(Role::Adc), Tier::SPlus, 52.8, 15.0, 6.0, 48_000),
        entry(412, Some(Role::Support), Tier::A, 50.9, 8.0, 4.0, 15_000),
    ];

    assert!(model.apply_response(seq, Ok(raw), &catalog));
    let ids: Vec<u32> = model.rows.iter().map(|r| r.entry.champion_id.0).collect();
    // S+ tie-break: same 52.8% WR -> higher matches first (48k vs 30k),
    // then lower champion_id (103 < 145) for deterministic ordering.
    assert_eq!(ids, vec![103, 145, 266, 64, 412]);
    assert_eq!(model.rows[0].pos, 1);
    assert_eq!(model.rows[4].pos, 5);
    assert_eq!(model.packs.len(), 3);
    assert_eq!(model.packs[0].tier, Tier::SPlus);
    assert_eq!(model.packs[0].entries.len(), 3);
}

#[test]
fn search_normalization_role_filter_and_table_bidirectional_sort() {
    let catalog = sample_catalog();
    let mut model = TierListModel::default();
    let (seq, _) = model.begin_request();
    model.apply_response(
        seq,
        Ok(vec![
            entry(103, Some(Role::Mid), Tier::SPlus, 52.8, 12.4, 9.1, 48_920),
            entry(145, Some(Role::Adc), Tier::S, 51.2, 18.6, 7.2, 74_890),
            entry(64, Some(Role::Jungle), Tier::A, 50.6, 14.3, 11.5, 53_120),
            entry(31, Some(Role::Top), Tier::B, 49.4, 3.1, 1.2, 12_000),
        ]),
        &catalog,
    );

    // Apostrophe and space normalization
    assert_eq!(normalize_query("Kai'Sa"), "kaisa");
    assert_eq!(normalize_query("Cho\u{2019}Gath"), "chogath");
    assert_eq!(normalize_query("Lee Sin"), "leesin");

    model.set_search("kaisa".into(), &catalog);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(145));

    model.set_search("chogath".into(), &catalog);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(31));

    model.set_search(String::new(), &catalog);
    model.select_role(Some(Role::Mid), &catalog);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(103));
    assert!(!model.is_matrix());

    // Switch to Table and test bidirectional sort + 3rd click reset
    model.select_role(None, &catalog);
    model.set_view_style(ViewStyle::Table, &catalog);
    model.toggle_sort(SortField::PickRate, &catalog);
    assert_eq!(model.sort_field, Some(SortField::PickRate));
    assert_eq!(model.sort_dir, SortDir::Desc);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(145)); // 18.6% PR

    model.toggle_sort(SortField::PickRate, &catalog);
    assert_eq!(model.sort_dir, SortDir::Asc);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(31)); // 3.1% PR

    model.toggle_sort(SortField::PickRate, &catalog);
    assert_eq!(model.sort_field, None);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(103)); // Back to S+ default

    // BanRate and Matches sorting
    model.toggle_sort(SortField::BanRate, &catalog);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(64)); // 11.5% BR
    model.toggle_sort(SortField::Matches, &catalog);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(145)); // 74,890 games

    // Virtual table row tier-rail flags & end-of-tier offsets
    assert!(model.table_rows.first().unwrap().is_first_in_tier);
    assert!(model.table_rows.last().unwrap().is_last_in_tier);
    assert_eq!(model.table_rows.last().unwrap().rows_from_tier_end, 0);

    // Tier rail filter: clicking a tier narrows Board/Table to that tier; clicking again clears it
    model.toggle_tier(Tier::SPlus, &catalog);
    assert_eq!(model.tier, Some(Tier::SPlus));
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.packs.len(), 1);
    assert_eq!(model.packs[0].tier, Tier::SPlus);
    assert!(model.table_rows.iter().all(|r| r.tier == Tier::SPlus));

    // Switching directly to another tier replaces the active tier filter
    model.toggle_tier(Tier::A, &catalog);
    assert_eq!(model.tier, Some(Tier::A));
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(64));

    // Clicking the same tier again restores all tiers
    model.toggle_tier(Tier::A, &catalog);
    assert_eq!(model.tier, None);
    assert_eq!(model.rows.len(), 4);

    // Tier filter combines with role filter and clears on reset_filters
    model.toggle_tier(Tier::S, &catalog);
    model.select_role(Some(Role::Adc), &catalog);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(145));
    model.reset_filters(&catalog);
    assert_eq!(model.tier, None);
    assert_eq!(model.role, None);
    assert_eq!(model.rows.len(), 4);
}

#[test]
fn stale_response_ignored_on_fast_mode_switch_and_error_recovery() {
    let catalog = sample_catalog();
    let mut model = TierListModel::default();

    let (seq1, filter1) = model.begin_request();
    assert_eq!(filter1.mode, GameMode::RankedSolo);

    // User switches to ARAM before RankedSolo finishes
    assert!(model.select_mode(GameMode::Aram, &catalog));
    let (seq2, filter2) = model.begin_request();
    assert_eq!(filter2.mode, GameMode::Aram);
    assert_ne!(seq1, seq2);

    // Late RankedSolo response arrives -> MUST be ignored
    let accepted_stale = model.apply_response(
        seq1,
        Ok(vec![entry(
            103,
            Some(Role::Mid),
            Tier::SPlus,
            52.8,
            12.0,
            9.0,
            40_000,
        )]),
        &catalog,
    );
    assert!(!accepted_stale);
    assert!(model.loading);
    assert!(model.rows.is_empty());

    // Current ARAM response arrives -> accepted
    let accepted_cur = model.apply_response(
        seq2,
        Ok(vec![entry(222, None, Tier::SPlus, 55.4, 9.8, 0.0, 31_200)]),
        &catalog,
    );
    assert!(accepted_cur);
    assert!(!model.loading);
    assert_eq!(model.rows.len(), 1);
    assert_eq!(model.rows[0].entry.champion_id, ChampionId(222));

    // Simulated network error + retry recovery
    let (seq3, _) = model.begin_request();
    assert!(model.apply_response(seq3, Err("timeout".into()), &catalog));
    assert_eq!(model.error.as_deref(), Some("timeout"));
    // Previous entries remain visible on error (no blank flash)
    assert_eq!(model.rows.len(), 1);

    let (seq4, _) = model.begin_request();
    assert!(model.apply_response(
        seq4,
        Ok(vec![entry(222, None, Tier::SPlus, 55.4, 9.8, 0.0, 31_200)]),
        &catalog
    ));
    assert!(model.error.is_none());
}

#[test]
fn escape_sequence_and_champion_selection_navigation_event() {
    let catalog = sample_catalog();
    let mut model = TierListModel::default();
    let (seq, _) = model.begin_request();
    model.apply_response(
        seq,
        Ok(vec![
            entry(103, Some(Role::Mid), Tier::SPlus, 52.8, 12.4, 9.1, 48_920),
            entry(266, Some(Role::Top), Tier::S, 52.1, 10.8, 14.3, 41_210),
        ]),
        &catalog,
    );

    // 1. Open menu + search text + search focused -> Escape closes menu first
    model.open_menu = Some(OpenMenu::Mode);
    model.set_search("aatrox".into(), &catalog);
    assert_eq!(
        model.handle_escape(true, &catalog),
        EscapeAction::ClosedMenu
    );
    assert_eq!(model.open_menu, None);
    assert_eq!(model.search, "aatrox");

    // Enter selects first filtered result with exact (champion_id, role, mode)
    let evt = model.select_first_result().expect("expected first result");
    assert_eq!(
        evt,
        ChampionSelectedEvent {
            champion_id: ChampionId(266),
            role: Some(Role::Top),
            mode: GameMode::RankedSolo,
        }
    );
    assert_eq!(model.last_selected, Some(evt));

    // 2. Next Escape clears search
    assert_eq!(
        model.handle_escape(true, &catalog),
        EscapeAction::ClearedSearch
    );
    assert!(model.search.is_empty());
    assert_eq!(model.rows.len(), 2);

    // 3. Next Escape blurs search
    assert_eq!(
        model.handle_escape(true, &catalog),
        EscapeAction::BlurSearch
    );

    // 4. Subsequent Escape when blurred does nothing
    assert_eq!(model.handle_escape(false, &catalog), EscapeAction::Nothing);

    // Drill-down from Matrix header switches to Table + selected role
    model.drill_into_role(Role::Top, &catalog);
    assert_eq!(model.view_style, ViewStyle::Table);
    assert_eq!(model.role, Some(Role::Top));
    assert_eq!(model.rows.len(), 1);
    assert_eq!(fmt_pct(52.14), "52.1%");
    assert_eq!(fmt_int(48_920), "48,920");
}

#[test]
fn lru_image_cache_enforces_separate_cpu_and_gpu_byte_budgets() {
    // 64x64 BGRA = 16,384 decoded bytes; row_pitch = 256 -> 16,384 GPU bytes per image.
    // Cap at 40,000 bytes so at most 2 images fit simultaneously.
    let cache = SharedImageCache::new(40_000, 40_000);
    let make_img = |v: u8| RgbaImage::from_pixel(64, 64, Rgba([v, v, v, 255]));

    cache.insert_bgra("a".into(), make_img(1));
    cache.insert_bgra("b".into(), make_img(2));
    let s1 = cache.stats();
    assert_eq!(s1.entry_count, 2);
    assert_eq!(s1.decoded_bytes, 32_768);
    assert_eq!(s1.gpu_texture_bytes, 32_768);
    assert_eq!(s1.evictions, 0);

    // Inserting a 3rd image must evict LRU ("a") and queue it for GPU drop
    cache.insert_bgra("c".into(), make_img(3));
    let s2 = cache.stats();
    assert_eq!(s2.entry_count, 2);
    assert!(s2.decoded_bytes <= 40_000);
    assert!(s2.gpu_texture_bytes <= 40_000);
    assert_eq!(s2.evictions, 1);

    let evicted = cache.take_evicted_gpu_images();
    assert_eq!(evicted.len(), 1);
    assert!(cache.take_evicted_gpu_images().is_empty());
}

#[test]
fn rift_scene_day_night_and_cached_vs_procedural_cost() {
    let day = atmosphere(13.5);
    let night = atmosphere(23.0);
    assert!(day.sun);
    assert!(day.daylight > 0.9);
    assert!(!night.sun);
    assert!(night.stars > 0.9);

    let t0 = Instant::now();
    let rift_day = render_rift_bgra(&day);
    let rift_gen_us = t0.elapsed().as_micros();
    assert_eq!(rift_day.dimensions(), (896, 144));

    let t1 = Instant::now();
    let valley_w = render_valley_bgra(&night, false);
    let valley_gen_us = t1.elapsed().as_micros();
    assert_eq!(valley_w.dimensions(), (336, 1080));

    // SceneCache must not regenerate within the same minute
    let mut sc = SceneCache::new(13.5, false);
    let (changed_same, stale_same) = sc.sync(13.5, false);
    assert!(!changed_same);
    assert!(stale_same.is_empty());

    // Crossing >= 1400px reveals valleys without regenerating rift
    let rift_before_valleys = std::sync::Arc::clone(&sc.rift);
    let (changed_wide, stale_wide) = sc.sync(13.5, true);
    assert!(changed_wide);
    assert!(stale_wide.is_empty());
    assert!(sc.west.is_some() && sc.east.is_some());
    assert!(std::sync::Arc::ptr_eq(&rift_before_valleys, &sc.rift));

    // Narrowing below 1400px releases valleys without rebuilding header
    let (changed_narrow, stale_narrow) = sc.sync(13.5, false);
    assert!(changed_narrow);
    assert_eq!(stale_narrow.len(), 2);
    assert!(sc.west.is_none() && sc.east.is_none());
    assert!(std::sync::Arc::ptr_eq(&rift_before_valleys, &sc.rift));

    // Re-reveal valleys, then changing minute regenerates all 3 and returns old GPU images
    let (changed_wide2, stale_wide2) = sc.sync(13.5, true);
    assert!(changed_wide2);
    assert!(stale_wide2.is_empty());
    let (changed_time, stale_time) = sc.sync(23.0, true);
    assert!(changed_time);
    assert_eq!(stale_time.len(), 3);

    // Panorama rendering comparison (Stage 1.3):
    // Cached RenderImage uploads 896x144 (516 KB) ONCE per minute (0 CPU work per frame, 1 GPU quad).
    // Generating it on CPU takes only a few milliseconds once per minute.
    println!(
        "Rift panorama benchmark: rift_896x144_gen={}us, valley_336x1080_gen={}us (0us/frame cached)",
        rift_gen_us, valley_gen_us
    );
}

fn diff_pixel_coords(a: &RgbaImage, b: &RgbaImage) -> Vec<(u32, u32)> {
    assert_eq!(a.dimensions(), b.dimensions());
    let mut out = Vec::new();
    for (x, y, pa) in a.enumerate_pixels() {
        if pa != b.get_pixel(x, y) {
            out.push((x, y));
        }
    }
    out
}

#[test]
fn patyna_deterministic_six_layers_midnight_dawn_and_shore_clipping() {
    let day = PatynaPreparedScene::new(12.5, PATYNA_DEFAULT_SEED); // 12:30
    let sunset = PatynaPreparedScene::new(18.0 + 50.0 / 60.0, PATYNA_DEFAULT_SEED); // 18:50
    let dusk = PatynaPreparedScene::new(20.0 + 21.0 / 60.0, PATYNA_DEFAULT_SEED); // 20:21
    let night = PatynaPreparedScene::new(23.0, PATYNA_DEFAULT_SEED); // 23:00

    // 1. Determinism & stable terrain separate from motion lighting
    let day_repeat = PatynaPreparedScene::new(12.5, PATYNA_DEFAULT_SEED);
    assert_eq!(
        day.compose_header_bgra(8.0, PatynaEffects::ALL).as_raw(),
        day_repeat
            .compose_header_bgra(8.0, PatynaEffects::ALL)
            .as_raw(),
        "Same civil time, motion seconds, seed, size and effects must reproduce identical frame"
    );
    assert_eq!(
        day.compose_header_bgra(1.0, PatynaEffects::NONE).as_raw(),
        day.compose_header_bgra(11.0, PatynaEffects::NONE).as_raw(),
        "Static terrain must remain fixed across motion seconds when all 6 layers are disabled"
    );

    // 2. Clouds: present and drifting between t=1s and t=11s at 12:30, dimmed at night
    let no_clouds = PatynaEffects {
        clouds: false,
        ..PatynaEffects::ALL
    };
    let day_c1 = day.compose_header_bgra(1.0, PatynaEffects::ALL);
    let day_c11 = day.compose_header_bgra(11.0, PatynaEffects::ALL);
    let day_nc1 = day.compose_header_bgra(1.0, no_clouds);
    let day_nc11 = day.compose_header_bgra(11.0, no_clouds);
    let cloud_diff_1 = diff_pixel_coords(&day_c1, &day_nc1);
    let cloud_diff_11 = diff_pixel_coords(&day_c11, &day_nc11);
    assert!(!cloud_diff_1.is_empty(), "Clouds must be visible at 12:30");
    assert_ne!(
        cloud_diff_1, cloud_diff_11,
        "Clouds must drift between 1 s and 11 s"
    );

    // 3. Birds: visible & moving at 12:30 t=8s and t=10s; absent at t=22s, 23:00, and twilight
    let no_birds = PatynaEffects {
        birds: false,
        ..PatynaEffects::ALL
    };
    let b8 = diff_pixel_coords(
        &day.compose_header_bgra(8.0, PatynaEffects::ALL),
        &day.compose_header_bgra(8.0, no_birds),
    );
    let b10 = diff_pixel_coords(
        &day.compose_header_bgra(10.0, PatynaEffects::ALL),
        &day.compose_header_bgra(10.0, no_birds),
    );
    assert!(!b8.is_empty(), "Birds must appear at 12:30, t=8 s");
    assert!(!b10.is_empty(), "Birds must appear at 12:30, t=10 s");
    assert_ne!(b8, b10, "Birds must move between t=8 s and t=10 s");
    assert!(
        diff_pixel_coords(
            &day.compose_header_bgra(22.0, PatynaEffects::ALL),
            &day.compose_header_bgra(22.0, no_birds),
        )
        .is_empty(),
        "Birds must be absent during quiet interval (t=22 s)"
    );
    assert!(
        diff_pixel_coords(
            &night.compose_header_bgra(8.0, PatynaEffects::ALL),
            &night.compose_header_bgra(8.0, no_birds),
        )
        .is_empty(),
        "Birds must be absent at night (23:00)"
    );
    assert!(
        diff_pixel_coords(
            &dusk.compose_header_bgra(8.0, PatynaEffects::ALL),
            &dusk.compose_header_bgra(8.0, no_birds),
        )
        .is_empty(),
        "Birds must be absent when night intensity >= 0.15 (20:21)"
    );

    // 4. Tower lights: staggered dusk rise (18:40 -> 19:50 -> 21:00 -> 23:00), reversed at dawn
    let no_windows = PatynaEffects {
        windows: false,
        ..PatynaEffects::ALL
    };
    let dusk_hours = [18.0 + 40.0 / 60.0, 19.0 + 50.0 / 60.0, 21.0, 23.0];
    let dusk_counts: Vec<(usize, usize)> = dusk_hours
        .iter()
        .map(|&h| {
            let s = PatynaPreparedScene::new(h, PATYNA_DEFAULT_SEED);
            let lit = s.lit_header_window_count();
            let px = diff_pixel_coords(
                &s.compose_header_bgra(0.0, PatynaEffects::ALL),
                &s.compose_header_bgra(0.0, no_windows),
            )
            .len();
            (lit, px)
        })
        .collect();
    assert_eq!(dusk_counts[0], (0, 0), "No lit windows at 18:40");
    assert!(
        dusk_counts[1].0 > 0 && dusk_counts[1].1 > 0,
        "Partial tower lights expected at 19:50: {dusk_counts:?}"
    );
    assert!(
        dusk_counts[2].0 > dusk_counts[1].0 && dusk_counts[2].1 > dusk_counts[1].1,
        "More windows lit at 21:00 than 19:50: {dusk_counts:?}"
    );
    assert!(
        dusk_counts[3].0 >= dusk_counts[2].0 && dusk_counts[3].1 >= dusk_counts[2].1,
        "Full lights maintained at 23:00: {dusk_counts:?}"
    );
    // Reverse order at dawn (04:45 full -> 05:55 partial -> 07:05 off)
    let dawn_full = PatynaPreparedScene::new(4.75, PATYNA_DEFAULT_SEED).lit_header_window_count();
    let dawn_mid =
        PatynaPreparedScene::new(5.0 + 55.0 / 60.0, PATYNA_DEFAULT_SEED).lit_header_window_count();
    let dawn_off =
        PatynaPreparedScene::new(7.0 + 5.0 / 60.0, PATYNA_DEFAULT_SEED).lit_header_window_count();
    assert!(
        dawn_full > dawn_mid && dawn_mid > 0 && dawn_off == 0,
        "Tower lights must reverse at dawn: full={dawn_full}, mid={dawn_mid}, off={dawn_off}"
    );
    assert!(patyna_window_level(12.5) == 0.0);
    // Windows do not blink with motion time
    let win_only = PatynaEffects {
        windows: true,
        ..PatynaEffects::NONE
    };
    assert_eq!(
        night.compose_header_bgra(1.0, win_only).as_raw(),
        night.compose_header_bgra(3.0, win_only).as_raw(),
        "Tower windows must not blink with motion seconds"
    );

    // 5. Stars: fixed positions with independent twinkle at 23:00; zero pixels at 12:30
    let no_stars = PatynaEffects {
        stars: false,
        ..PatynaEffects::ALL
    };
    let stars_only = PatynaEffects {
        stars: true,
        ..PatynaEffects::NONE
    };
    let base_night = night.compose_header_bgra(1.0, PatynaEffects::NONE);
    let stars_t1 = night.compose_header_bgra(1.0, stars_only);
    let stars_t3 = night.compose_header_bgra(3.0, stars_only);
    let star_pos_t1 = diff_pixel_coords(&stars_t1, &base_night);
    let star_pos_t3 = diff_pixel_coords(&stars_t3, &base_night);
    assert!(!star_pos_t1.is_empty(), "Stars must be visible at 23:00");
    assert_eq!(
        star_pos_t1, star_pos_t3,
        "Star anchor positions must stay fixed while twinkling"
    );
    assert_ne!(
        stars_t1.as_raw(),
        stars_t3.as_raw(),
        "Star brightness must modulate between t=1 s and t=3 s"
    );
    assert!(
        diff_pixel_coords(
            &day.compose_header_bgra(8.0, PatynaEffects::ALL),
            &day.compose_header_bgra(8.0, no_stars),
        )
        .is_empty(),
        "Stars must contribute zero pixels at 12:30"
    );

    // 6. Fireflies: present & moving near trees at dusk & 23:00; absent at noon; open water clear
    let no_fireflies = PatynaEffects {
        fireflies: false,
        ..PatynaEffects::ALL
    };
    let ff_only = PatynaEffects {
        fireflies: true,
        ..PatynaEffects::NONE
    };
    let ff_t1 = diff_pixel_coords(&night.compose_header_bgra(1.0, ff_only), &base_night);
    let ff_t3 = diff_pixel_coords(&night.compose_header_bgra(3.0, ff_only), &base_night);
    assert!(!ff_t1.is_empty(), "Fireflies must be visible at 23:00");
    assert_ne!(
        ff_t1, ff_t3,
        "Fireflies must drift between t=1 s and t=3 s (unlike stationary stars)"
    );
    assert!(
        !diff_pixel_coords(
            &dusk.compose_header_bgra(2.0, PatynaEffects::ALL),
            &dusk.compose_header_bgra(2.0, no_fireflies),
        )
        .is_empty(),
        "Fireflies must fade in during twilight (20:21, night=0.38)"
    );
    assert!(
        diff_pixel_coords(
            &day.compose_header_bgra(8.0, PatynaEffects::ALL),
            &day.compose_header_bgra(8.0, no_fireflies),
        )
        .is_empty(),
        "Fireflies must be absent at noon (12:30)"
    );
    assert!(
        !night
            .valley_fireflies(false, 2.0, PatynaEffects::ALL)
            .is_empty()
    );
    assert!(
        day.valley_fireflies(false, 2.0, PatynaEffects::ALL)
            .is_empty()
    );

    // 7. Water reflections: active at noon, sunset and night; strictly clipped inside 18-row lake
    let no_water = PatynaEffects {
        water: false,
        ..PatynaEffects::ALL
    };
    for (label, scene) in [("noon", &day), ("sunset", &sunset), ("night", &night)] {
        let w1 = scene.compose_header_bgra(1.0, PatynaEffects::ALL);
        let w3 = scene.compose_header_bgra(3.0, PatynaEffects::ALL);
        let nw1 = scene.compose_header_bgra(1.0, no_water);
        let water_diff = diff_pixel_coords(&w1, &nw1);
        assert!(
            !water_diff.is_empty(),
            "Water reflections must contribute pixels at {label}"
        );
        // Every changed pixel must lie strictly inside the 18-row lake bounds (zero shore spill)
        for &(px, py) in &water_diff {
            let lx = (px / 2) as usize;
            let ly = (py / 2) as usize;
            assert!(
                (54..72).contains(&ly),
                "Water effect spilled outside 18-row lake vertically at {label}: y={ly}"
            );
            let (_, left, right) = scene.lake_row_bounds(ly - 54);
            assert!(
                lx >= left && lx < right,
                "Water effect spilled onto shore at {label}: row={} x={lx} bounds=[{left}, {right})",
                ly - 54
            );
        }
        let water_only = PatynaEffects {
            water: true,
            ..PatynaEffects::NONE
        };
        assert_ne!(
            scene.compose_header_bgra(1.0, water_only).as_raw(),
            scene.compose_header_bgra(3.0, water_only).as_raw(),
            "Water reflections must ripple between t=1 s and t=3 s at {label}"
        );
        let _ = w3;
    }

    // 8. Unified 800x382 full backdrop (1600x764) + animated top strip (960x164) + side effects
    let full_night_lit = night.render_full_backdrop_bgra(PatynaEffects::ALL);
    let full_night_unlit = night.render_full_backdrop_bgra(no_windows);
    assert_eq!(full_night_lit.dimensions(), (1600, 764));
    let full_win_diff = diff_pixel_coords(&full_night_lit, &full_night_unlit);
    assert!(
        full_win_diff.iter().any(|&(x, _)| x < 120),
        "Left side fortress/watchtower windows must light up at night"
    );
    assert!(
        full_win_diff.iter().any(|&(x, _)| x > 1480),
        "Right side fortress/watchtower windows must light up at night"
    );
    assert!(
        night.lit_all_window_count() > night.lit_header_window_count(),
        "All 5 fortresses/watchtowers must contribute windows beyond the header fortress"
    );
    let strip_day = day.compose_anim_strip_bgra(8.0, PatynaEffects::ALL);
    assert_eq!(strip_day.dimensions(), (960, 164));
    let strip_day_no_birds = day.compose_anim_strip_bgra(8.0, no_birds);
    assert!(
        !diff_pixel_coords(&strip_day, &strip_day_no_birds).is_empty(),
        "Animated strip must include daylight birds at t=8 s"
    );
    let side_ff_night = night.side_fireflies(2.0, PatynaEffects::ALL);
    assert!(
        side_ff_night.iter().any(|f| f.x < 60.0) && side_ff_night.iter().any(|f| f.x > 740.0),
        "Night side fireflies must drift over both left and right forests"
    );
    assert!(day.side_fireflies(2.0, PatynaEffects::ALL).is_empty());

    // 9. Midnight continuity (23:59 -> 00:00) & valley dimensions (336x1080)
    let before_midnight = PatynaPreparedScene::new(1439.0 / 60.0, PATYNA_DEFAULT_SEED);
    let at_midnight = PatynaPreparedScene::new(0.0, PATYNA_DEFAULT_SEED);
    assert_eq!(
        before_midnight
            .compose_header_bgra(1.0, PatynaEffects::ALL)
            .as_raw(),
        at_midnight
            .compose_header_bgra(1.0, PatynaEffects::ALL)
            .as_raw(),
        "23:59 -> 00:00 transition must be continuous with zero jump"
    );
    assert_eq!(
        before_midnight
            .compose_anim_strip_bgra(1.0, PatynaEffects::ALL)
            .as_raw(),
        at_midnight
            .compose_anim_strip_bgra(1.0, PatynaEffects::ALL)
            .as_raw(),
        "23:59 -> 00:00 transition on animated strip must be continuous"
    );
    assert_eq!(
        night
            .render_valley_bgra(false, 2.0, PatynaEffects::ALL)
            .dimensions(),
        (336, 1080)
    );
    assert_eq!(
        night
            .render_valley_bgra(true, 2.0, PatynaEffects::ALL)
            .dimensions(),
        (336, 1080)
    );

    // 10. Clock jumps & suspend/resume recovery in SceneCache
    let mut cache = SceneCache::new_with_motion(12.5, 4.0, true);
    let (changed_jump, stale_jump) = cache.sync_with_motion(23.0, 4.0, true);
    assert!(changed_jump && stale_jump.len() == 3);
    let (changed_back, stale_back) = cache.sync_with_motion(6.6667, 4.0, true);
    assert!(changed_back && stale_back.len() == 3);
    let (changed_wrap, stale_wrap) = cache.sync_with_motion(24.0 + 6.6667, 4.0, true);
    assert!(!changed_wrap && stale_wrap.is_empty());
}

#[tokio::test]
async fn local_core_service_matches_tauri_dataset() {
    let svc = LocalCoreDataService::new();
    let _ = svc.initialize_catalog(false).await;
    let cat = svc.get_catalog().await.expect("catalog");
    let index = CatalogIndex::from_static(&cat);
    assert!(!index.champions.is_empty());

    for mode in [
        GameMode::RankedSolo,
        GameMode::Aram,
        GameMode::AramMayhem,
        GameMode::Arena,
    ] {
        let entries = svc
            .get_tier_list(TierListFilter {
                mode,
                role: None,
                rank: RankTier::EmeraldPlus,
                search: None,
            })
            .await
            .expect("tier list");
        assert!(!entries.is_empty(), "expected entries for {mode:?}");

        let mut model = TierListModel {
            mode,
            ..Default::default()
        };
        let (seq, _) = model.begin_request();
        model.apply_response(seq, Ok(entries), &index);
        assert!(!model.rows.is_empty());
        // Verify sorted tier invariant
        for win in model.rows.windows(2) {
            assert!(win[0].entry.tier <= win[1].entry.tier);
        }
    }
}
