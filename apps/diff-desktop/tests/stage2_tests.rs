//! Stage 2 automated verification suite covering:
//! - 2.1 Champion (builds, runes, skill priority, matchups, 2|3|4|5 item matrix, Runeterra Bayer 4x4 dithering, LCU import)
//! - 2.2 Draft (DraftEngine analysis, pick/ban candidates, fixture replay, mock lifecycle ChampSelect -> InGame -> Disconnected)
//! - 2.3 Augments (search, champion & rarity filters, ARAM Mayhem detected roll, disconnect state clearing)
//! - 2.4 Settings (config persistence across restarts, cache & LCU status)
//! - 2.5 Global elements (Command Palette modes & fuzzy ordering, NavHistory back/forward)

use std::collections::HashMap;
use std::sync::Arc;

use diff_desktop::data::{
    CatalogIndex, DesktopBackend, LocalCoreDataService, TierListDataService, TierListModel,
    ViewStyle,
};
use diff_desktop::models::{
    AppTab, AugmentsModel, DraftPickerTarget, MatchupSort, NavHistory, PaletteItem, PaletteMode,
    build_draft_candidates, build_item_sets_for_size, build_palette_items, compute_skill_priority,
    create_sample_draft, filter_and_sort_matchups,
};
use diff_desktop::regions::{
    RuneterraRegion, champion_region_profile, dither_hero_splash_bgra, render_region_valley_bgra,
};
use diff_types::{
    AppEvent, AppPhase, AugmentId, AugmentRarity, ChampionId, GameMode, ItemId, MockScenario,
    RankTier, Role, SkillKey, TierListFilter,
};

async fn make_local_backend_and_catalog() -> (Arc<LocalCoreDataService>, CatalogIndex) {
    let backend = Arc::new(LocalCoreDataService::for_testing());
    backend
        .initialize_catalog(false)
        .await
        .expect("catalog init");
    let raw = backend.get_catalog().await.expect("get_catalog");
    let catalog = CatalogIndex::from_static(&raw);
    (backend, catalog)
}

#[tokio::test]
async fn stage2_1_champion_open_from_tierlist_and_return() {
    let (backend, catalog) = make_local_backend_and_catalog().await;
    let mut tl = TierListModel::default();
    let (seq, filter) = tl.begin_request();
    let entries = backend.get_tier_list(filter).await.expect("tier list");
    assert!(tl.apply_response(seq, Ok(entries), &catalog));
    assert!(!tl.rows.is_empty());

    // Open champion from Board mode and verify exact (champion_id, role, mode)
    let first = tl.rows[0].entry.clone();
    let evt = tl.select_champion(first.champion_id, first.role);
    assert_eq!(evt.champion_id, first.champion_id);
    assert_eq!(evt.role, first.role);
    assert_eq!(evt.mode, GameMode::RankedSolo);

    // Navigate Tier List -> Champion -> Back to Tier List
    let mut nav = NavHistory::default();
    assert_eq!(nav.current().tab, AppTab::TierList);
    nav.navigate(AppTab::Champion, Some(evt.champion_id), Some(evt.role));
    assert_eq!(nav.current().tab, AppTab::Champion);
    assert_eq!(nav.current().champion_id, evt.champion_id);
    assert_eq!(nav.current().role, evt.role);
    assert!(nav.back());
    assert_eq!(nav.current().tab, AppTab::TierList);
    assert!(nav.forward());
    assert_eq!(nav.current().tab, AppTab::Champion);

    // Open from Table mode as well
    tl.set_view_style(ViewStyle::Table, &catalog);
    let table_first = tl.select_first_result().expect("first table result");
    assert_eq!(table_first.mode, GameMode::RankedSolo);

    // Fetch full build & run mock LCU rune/spell import
    let build = backend
        .get_champion_build(evt.champion_id, evt.mode, evt.role)
        .await
        .expect("champion build");
    assert_eq!(build.champion_id, evt.champion_id);
    assert!(!build.runes.selected_perk_ids.is_empty());

    let skill_prio = compute_skill_priority(&build.skill_order);
    assert_ne!(skill_prio[0], skill_prio[1]);
    assert_ne!(skill_prio[1], skill_prio[2]);
    assert!(!skill_prio.contains(&SkillKey::R));

    // Item matrix sizes 2, 3, 4, 5
    for sz in [2usize, 3, 4, 5] {
        let sets = build_item_sets_for_size(&build, sz);
        // Either exact or synthesized sets must not panic and stay bounded
        assert!(sets.len() <= 8);
    }

    // Matchup filtering & sorting
    let strong = filter_and_sort_matchups(&build.matchups, &catalog, "", MatchupSort::Strong);
    let weak = filter_and_sort_matchups(&build.matchups, &catalog, "", MatchupSort::Weak);
    if strong.len() >= 2 {
        assert!(strong[0].delta >= strong[1].delta);
        assert!(weak[0].delta <= weak[1].delta);
    }

    // Mock LCU rune + spell import succeeds
    let rune_msg = backend
        .import_champion_runes(evt.champion_id, evt.mode, evt.role)
        .await
        .expect("mock rune import");
    assert!(!rune_msg.is_empty());

    let spell_msg = backend
        .import_champion_spells(evt.champion_id, evt.mode, evt.role)
        .await
        .expect("mock spell import");
    assert!(!spell_msg.is_empty());

    let build_msg = backend
        .import_champion_build(ChampionId(157), GameMode::AramMayhem, None, None)
        .await
        .expect("mock build import");
    assert!(!build_msg.is_empty());
}

#[test]
fn stage2_1_runeterra_regions_and_bayer_dithering() {
    // Region resolution covers explicit champion keys and tag fallbacks
    let ahri = champion_region_profile(Some("Ahri"), &["Mage".into()]);
    assert_eq!(ahri.region, RuneterraRegion::Ionia);
    let darius = champion_region_profile(Some("Darius"), &["Fighter".into()]);
    assert_eq!(darius.region, RuneterraRegion::Noxus);
    let jinx = champion_region_profile(Some("Jinx"), &["Marksman".into()]);
    assert_eq!(jinx.region, RuneterraRegion::Zaun);
    let unknown = champion_region_profile(Some("UnknownChamp"), &["Tank".into()]);
    assert_eq!(unknown.region, RuneterraRegion::Freljord);

    // Bayer 4x4 splash dithering outputs 760x220 BGRA RgbaImage with dark left fade
    let src_img = image::RgbaImage::from_fn(256, 128, |_, _| image::Rgba([200, 140, 180, 255]));
    let dithered = dither_hero_splash_bgra(&src_img, ahri.region, ahri.cross, Some("Ahri"));
    assert_eq!(dithered.dimensions(), (760, 220));
    // Leftmost column is masked down to near-zero alpha; right-center retains visible signal
    let left_alpha = dithered.get_pixel(2, 110).0[3];
    let right_alpha = dithered.get_pixel(520, 110).0[3];
    assert!(right_alpha > left_alpha);

    // Regional widescreen valley renders exact 336x1080 BGRA image
    let valley = render_region_valley_bgra(RuneterraRegion::Ionia, false);
    assert_eq!(valley.dimensions(), (336, 1080));
    assert!(valley.pixels().any(|px| px.0[3] > 0));
}

#[tokio::test]
async fn stage2_2_draft_engine_fixtures_and_mock_lifecycle() {
    let (backend, catalog) = make_local_backend_and_catalog().await;

    // 1. Sample draft -> DraftEngine analysis
    let sample = create_sample_draft(&catalog);
    let analyzed = backend
        .analyze_draft(sample.clone(), Some(Role::Mid))
        .await
        .expect("analyze_draft");
    assert!(analyzed.win_probability.is_some());
    assert!(analyzed.ally_damage.is_some());

    // 2. Pick/Ban candidates exclude already picked & banned champions
    let tier_entries = backend
        .get_tier_list(TierListFilter {
            mode: GameMode::RankedSolo,
            role: Some(Role::Mid),
            rank: RankTier::EmeraldPlus,
            search: None,
        })
        .await
        .expect("draft tier list");

    let picks = build_draft_candidates(&analyzed, &tier_entries, &[], &catalog, "", false);
    let bans = build_draft_candidates(&analyzed, &tier_entries, &[], &catalog, "", true);
    assert!(!picks.is_empty());
    assert!(!bans.is_empty());

    let taken: std::collections::HashSet<ChampionId> = analyzed
        .allies
        .iter()
        .chain(analyzed.enemies.iter())
        .filter_map(|s| s.champion_id)
        .chain(analyzed.ally_bans.iter().copied())
        .chain(analyzed.enemy_bans.iter().copied())
        .collect();
    assert!(picks.iter().all(|c| !taken.contains(&c.champion_id)));
    assert!(bans.iter().all(|c| !taken.contains(&c.champion_id)));

    // 3. Replay built-in fixtures
    let fixtures = backend.list_fixtures().await.expect("list_fixtures");
    assert!(!fixtures.is_empty());
    let replayed = backend
        .replay_fixture(fixtures[0].id.clone())
        .await
        .expect("replay_fixture");
    assert_ne!(replayed.phase, AppPhase::Disconnected);

    // 4. Mock scenario lifecycle: ChampSelect -> InGame -> Disconnected
    let mut rx = backend.subscribe_events().await.expect("subscribe_events");

    let snap_cs = backend
        .apply_mock_scenario(MockScenario::RankedChampSelect)
        .await
        .expect("ranked champ select");
    assert_eq!(snap_cs.phase, AppPhase::ChampSelect);
    assert!(snap_cs.draft.is_some());

    let snap_ig = backend
        .apply_mock_scenario(MockScenario::AramMayhemInGame)
        .await
        .expect("aram mayhem in-game");
    assert_eq!(snap_ig.phase, AppPhase::InGame);
    assert!(snap_ig.live_game.is_some());

    // Verify AugmentOptionsDetected was broadcast on EventBus
    let mut saw_augments = false;
    while let Ok(evt) = rx.try_recv() {
        if let AppEvent::AugmentOptionsDetected { options } = evt
            && !options.is_empty()
        {
            saw_augments = true;
        }
    }
    assert!(
        saw_augments,
        "Expected AugmentOptionsDetected during AramMayhemInGame"
    );

    let snap_off = backend
        .apply_mock_scenario(MockScenario::Disconnected)
        .await
        .expect("disconnect");
    assert_eq!(snap_off.phase, AppPhase::Disconnected);
    assert!(snap_off.draft.is_none());
    assert!(snap_off.live_game.is_none());
}

#[tokio::test]
async fn stage2_3_augments_search_detected_roll_and_disconnect_clear() {
    let (backend, catalog) = make_local_backend_and_catalog().await;

    let recs = backend
        .get_augment_tier_list(Some(ChampionId(222)))
        .await
        .expect("augment tier list");
    assert!(!recs.is_empty());

    let mut model = AugmentsModel {
        champion_filter: Some(ChampionId(222)),
        recs: recs.clone(),
        rarity: Some(AugmentRarity::Prismatic),
        ..Default::default()
    };

    // Rarity filter
    let prism = model.filtered_recs(&catalog);
    assert!(prism.iter().all(|r| r.rarity == AugmentRarity::Prismatic));

    // Search filter
    model.rarity = None;
    let sample_name = catalog
        .augments
        .get(&recs[0].augment_id)
        .map(|a| a.name.clone())
        .unwrap_or_default();
    if sample_name.len() >= 4 {
        model.search = sample_name[..4].to_string();
        let searched = model.filtered_recs(&catalog);
        assert!(searched.iter().any(|r| r.augment_id == recs[0].augment_id));
    }
    model.search.clear();

    // Detected ARAM Mayhem roll (3 cards with best pick flagged)
    let detected: Vec<AugmentId> = recs.iter().take(3).map(|r| r.augment_id).collect();
    model.detected_options = detected.clone();
    let cards = model.detected_cards();
    assert_eq!(cards.len(), detected.len());
    assert!(cards.iter().any(|(_, is_best)| *is_best));

    // Disconnect clears detected roll state
    model.clear_detected_on_disconnect();
    assert!(model.detected_options.is_empty());
    assert!(model.detected_cards().is_empty());

    // Filtered rows keep the meta score order instead of raw delta_pp order
    model.recs = recs;
    let filtered = model.filtered_recs(&catalog);
    assert!(
        filtered
            .windows(2)
            .all(|pair| pair[0].score >= pair[1].score)
    );
}

#[tokio::test]
async fn stage2_4_settings_config_persistence_and_status() {
    // 1. Isolated ConfigStore round-trip persistence across reload (no mutation of user's real config)
    let temp_dir =
        std::env::temp_dir().join(format!("diff-stage2-cfg-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    let cfg_path = temp_dir.join("config.json");

    let store1 = diff_core::ConfigStore::with_path(cfg_path.clone());
    let mut cfg = store1.load();
    cfg.auto_import_runes = false;
    cfg.preferred_mode = GameMode::AramMayhem;
    cfg.favorite_champions = vec![ChampionId(103), ChampionId(222)];
    cfg.meta_server_url = Some("http://127.0.0.1:3080".into());
    store1.save(&cfg).expect("save config");

    // Simulate process restart with a brand new ConfigStore instance
    let store2 = diff_core::ConfigStore::with_path(cfg_path);
    let reloaded = store2.load();
    assert!(!reloaded.auto_import_runes);
    assert_eq!(reloaded.preferred_mode, GameMode::AramMayhem);
    assert_eq!(
        reloaded.favorite_champions,
        vec![ChampionId(103), ChampionId(222)]
    );
    assert_eq!(
        reloaded.meta_server_url.as_deref(),
        Some("http://127.0.0.1:3080")
    );
    let _ = std::fs::remove_dir_all(&temp_dir);

    // 2. Cache & LCU status endpoints
    let (backend, _) = make_local_backend_and_catalog().await;
    let cache = backend.get_cache_status().await.expect("cache status");
    assert!(cache.champions_count > 100);
    let lcu = backend.get_lcu_status().await.expect("lcu status");
    assert!(matches!(
        lcu.phase,
        AppPhase::Disconnected | AppPhase::Lobby | AppPhase::ChampSelect | AppPhase::InGame
    ));
}

#[tokio::test]
async fn stage2_5_command_palette_and_shortcuts_model() {
    let (_, catalog) = make_local_backend_and_catalog().await;
    let pinned = vec![ChampionId(103)]; // Ahri

    // Empty query in Find mode surfaces pinned champions first
    let default_items = build_palette_items(&catalog, PaletteMode::Find, &pinned, "");
    assert!(!default_items.is_empty());
    assert_eq!(default_items[0], PaletteItem::Champion(ChampionId(103)));

    // Query matching page name returns Page item before Champions
    let page_items = build_palette_items(&catalog, PaletteMode::Find, &pinned, "draft");
    assert!(matches!(
        page_items.first(),
        Some(PaletteItem::Page(AppTab::Draft, "Draft"))
    ));

    // Pin & DraftPick modes only return Champion items (never Page items)
    let draft_items = build_palette_items(
        &catalog,
        PaletteMode::DraftPick(DraftPickerTarget::AllySlot(2)),
        &pinned,
        "ahri",
    );
    assert!(
        draft_items
            .iter()
            .all(|it| matches!(it, PaletteItem::Champion(_)))
    );
    assert!(draft_items.contains(&PaletteItem::Champion(ChampionId(103))));

    // Ensure no duplicate champion IDs in palette results
    let mut seen: HashMap<ChampionId, usize> = HashMap::new();
    for it in &default_items {
        if let PaletteItem::Champion(id) = it {
            *seen.entry(*id).or_default() += 1;
        }
    }
    assert!(seen.values().all(|&cnt| cnt == 1));
    let _ = ItemId(0);
}

#[tokio::test]
async fn stage2_1_patyna_builds_v5_model_invariants() {
    use diff_desktop::views::builds::model::{
        BUILD_RANKS, BuildRankFilter, apply_rune_selection, build_choices, build_diff_count,
        build_item_shop_view, ordered_spell_pair, rune_replaced_by, spell_pair_options,
        suggested_variant_for_matchup,
    };
    use diff_types::{ItemInfo, MatchupEntry, RuneId};

    let (backend, catalog) = make_local_backend_and_catalog().await;
    let build = backend
        .get_champion_build(ChampionId(103), GameMode::RankedSolo, Some(Role::Mid))
        .await
        .expect("ahri build");

    // 1. Spell options always surface pick rates & D/F swap respects keybind preference
    let spells = spell_pair_options(&build);
    assert!(spells.len() >= 2);
    assert!(spells.iter().all(|s| s.pick_rate > 0.0));
    let raw_pair = spells[0].spells;
    let swapped = ordered_spell_pair(raw_pair, true);
    assert_eq!(swapped, [raw_pair[1], raw_pair[0]]);

    // 2. Diff count tracks runes, spell choice, and custom item route, NEVER D/F swap
    let base_perks = &build.runes.selected_perk_ids;
    assert_eq!(build_diff_count(base_perks, None, 0, &[None; 6]), 0);
    assert_eq!(build_diff_count(base_perks, None, 1, &[None; 6]), 1);
    let mut custom_route = [None; 6];
    custom_route[0] = build.items.core.first().copied();
    assert_eq!(build_diff_count(base_perks, None, 1, &custom_route), 2);

    // 3. Rune replacement preview & selection
    let sub_runes = catalog
        .runes_by_style
        .get(&build.runes.sub_style_id)
        .map(Vec::as_slice);
    let shard_new = if base_perks.get(6) == Some(&RuneId(5008)) {
        RuneId(5005)
    } else {
        RuneId(5008)
    };
    let replaced = rune_replaced_by(base_perks, sub_runes, 6, false, shard_new);
    assert_eq!(replaced, base_perks.get(6).copied());
    let next_perks = apply_rune_selection(base_perks, sub_runes, 6, false, shard_new);
    assert_eq!(next_perks[6], shard_new);
    assert_eq!(
        build_diff_count(base_perks, Some(&next_perks), 0, &[None; 6]),
        1
    );

    // 4. 6-column interactive item shop cross-filters matching sets cleanly
    let full_shop = build_item_shop_view(&build, &[None; 6]);
    assert!(!full_shop.matching_sets.is_empty());
    assert!(full_shop.columns.iter().all(|c| !c.is_empty()));
    let chosen_first = full_shop.columns[0][0].item_id;
    let mut route = [None; 6];
    route[0] = Some(chosen_first);
    let filtered_shop = build_item_shop_view(&build, &route);
    assert!(!filtered_shop.matching_sets.is_empty());
    assert!(
        filtered_shop
            .matching_sets
            .iter()
            .all(|s| s.slots[0] == chosen_first)
    );
    // Column 0 itself remains un-narrowed so the user can swap their first item directly
    assert_eq!(filtered_shop.columns[0].len(), full_shop.columns[0].len());

    // 5. Minimum rank filter covers all 10 tiers and round-trips RankTier cleanly
    assert_eq!(BUILD_RANKS.len(), 10);
    assert_eq!(
        BuildRankFilter::from_rank_tier(RankTier::EmeraldPlus),
        BuildRankFilter::EmeraldPlus
    );
    assert_eq!(
        BuildRankFilter::DiamondPlus.to_rank_tier(),
        Some(RankTier::DiamondPlus)
    );

    // 6. Matchup adaptation picks valid variant index
    let choices = build_choices(&build);
    let tough = MatchupEntry {
        opponent_id: ChampionId(238),
        win_rate: 48.2,
        delta: -2.1,
        matches: 1200,
    };
    let easy = MatchupEntry {
        opponent_id: ChampionId(99),
        win_rate: 53.0,
        delta: 1.9,
        matches: 900,
    };
    assert!(suggested_variant_for_matchup(&tough, &choices) < choices.len());
    assert!(suggested_variant_for_matchup(&easy, &choices) < choices.len());

    // 7. ItemInfo backwards-compatible deserialization (missing `from` defaults to empty vec)
    let legacy_json =
        r#"{"id":3118,"name":"Malignance","gold":2700,"plaintext":"Burn","iconUrl":""}"#;
    let parsed: ItemInfo = serde_json::from_str(legacy_json).expect("legacy ItemInfo");
    assert!(parsed.from.is_empty());
}

#[tokio::test]
async fn stage2_2_draft_end_to_end_role_alignment_phase_transitions_and_live_ingame() {
    use diff_desktop::models::{
        DraftPhaseTab, auto_phase_tab_for_session, draft_from_live_game, draft_view_candidates,
        map_team_to_five_roles,
    };
    use diff_types::{DraftSessionPhase, DraftSlot, DraftState, LiveGamePlayer, LiveGameState};

    let (backend, catalog) = make_local_backend_and_catalog().await;

    // 1. Out-of-order LCU slots (pick order: Support first, Mid local player second)
    //    and enemy team with hidden assigned_position (Riot Ranked Solo behavior)
    let allies = vec![
        DraftSlot {
            cell_id: 0,
            champion_id: Some(ChampionId(412)), // Thresh
            assigned_role: Some(Role::Support),
            is_local_player: false,
            completed: true,
            is_acting: false,
            is_hovering: false,
        },
        DraftSlot {
            cell_id: 1,
            champion_id: Some(ChampionId(103)), // Ahri hovered by local Mid
            assigned_role: Some(Role::Mid),
            is_local_player: true,
            completed: false,
            is_acting: true,
            is_hovering: true,
        },
        DraftSlot {
            cell_id: 2,
            champion_id: Some(ChampionId(266)), // Aatrox
            assigned_role: Some(Role::Top),
            is_local_player: false,
            completed: true,
            is_acting: false,
            is_hovering: false,
        },
    ];
    let enemies = vec![
        DraftSlot {
            cell_id: 5,
            champion_id: Some(ChampionId(517)), // Sylas (role hidden by Riot)
            assigned_role: None,
            is_local_player: false,
            completed: true,
            is_acting: false,
            is_hovering: false,
        },
        DraftSlot {
            cell_id: 6,
            champion_id: Some(ChampionId(222)), // Jinx (role hidden by Riot)
            assigned_role: None,
            is_local_player: false,
            completed: true,
            is_acting: false,
            is_hovering: false,
        },
    ];

    let aligned_allies = map_team_to_five_roles(&allies, &catalog, true);
    assert_eq!(
        aligned_allies[0].and_then(|s| s.champion_id),
        Some(ChampionId(266)),
        "Top column must hold Aatrox regardless of cell_id"
    );
    assert_eq!(
        aligned_allies[2].and_then(|s| s.champion_id),
        Some(ChampionId(103)),
        "Mid column must hold local player Ahri"
    );
    assert_eq!(
        aligned_allies[4].and_then(|s| s.champion_id),
        Some(ChampionId(412)),
        "Support column must hold Thresh"
    );

    let aligned_enemies = map_team_to_five_roles(&enemies, &catalog, true);
    assert_eq!(
        aligned_enemies[2].and_then(|s| s.champion_id),
        Some(ChampionId(517)),
        "Enemy Sylas with hidden role should align into Mid column"
    );
    assert_eq!(
        aligned_enemies[3].and_then(|s| s.champion_id),
        Some(ChampionId(222)),
        "Enemy Jinx with hidden role should align into ADC column"
    );

    // 2. Auto phase transitions: Banning -> Picking -> Setup (on lock-in / Finalization)
    let mut draft = DraftState {
        mode: GameMode::RankedSolo,
        allies,
        enemies,
        ally_bans: vec![ChampionId(238)],
        enemy_bans: vec![ChampionId(157)],
        bench_champions: vec![],
        local_champion: Some(ChampionId(103)),
        win_probability: Some(51.2),
        ally_damage: None,
        recommendations: vec![],
        session_phase: DraftSessionPhase::Banning,
        local_action_id: Some(2),
        local_action_type: Some("ban".into()),
        local_action_in_progress: true,
        phase_time_left_ms: Some(18_000),
    };
    assert_eq!(auto_phase_tab_for_session(&draft), Some(DraftPhaseTab::Ban));

    draft.session_phase = DraftSessionPhase::Picking;
    draft.local_action_type = Some("pick".into());
    assert_eq!(
        auto_phase_tab_for_session(&draft),
        Some(DraftPhaseTab::Pick)
    );

    // Local player's uncompleted hover remains selectable in pick candidates
    let tier_entries = backend
        .get_tier_list(TierListFilter {
            mode: GameMode::RankedSolo,
            role: Some(Role::Mid),
            rank: RankTier::EmeraldPlus,
            search: None,
        })
        .await
        .expect("mid tier list");
    let analyzed = backend
        .analyze_draft(draft.clone(), Some(Role::Mid))
        .await
        .expect("analyze hovered draft");
    let cands = draft_view_candidates(
        &analyzed,
        &tier_entries,
        &[],
        &catalog,
        "",
        false,
        Role::Mid,
    );
    assert!(
        cands.iter().any(|c| c.champion_id == ChampionId(103)),
        "Hovered local champion should not be filtered out of pick candidates"
    );

    // Once locked in, auto phase advances to Setup (Build)
    draft.allies[1].completed = true;
    draft.allies[1].is_hovering = false;
    assert_eq!(
        auto_phase_tab_for_session(&draft),
        Some(DraftPhaseTab::Build)
    );

    // 3. Live In-Game synthesis preserves Champ Select bans and populates 5v5 teams
    let live = LiveGameState {
        champion_id: ChampionId(103),
        mode: GameMode::RankedSolo,
        game_time_secs: 615.0,
        level: 9,
        current_items: vec![ItemId(3118), ItemId(3020)],
        local_role: Some(Role::Mid),
        players: vec![
            LiveGamePlayer {
                champion_id: ChampionId(103),
                champion_name: "Ahri".into(),
                is_ally: true,
                is_local_player: true,
                assigned_role: Some(Role::Mid),
                level: 9,
                items: vec![ItemId(3118), ItemId(3020)],
                kills: 3,
                deaths: 1,
                assists: 4,
                creep_score: 98,
            },
            LiveGamePlayer {
                champion_id: ChampionId(517),
                champion_name: "Sylas".into(),
                is_ally: false,
                is_local_player: false,
                assigned_role: Some(Role::Mid),
                level: 8,
                items: vec![ItemId(3020)],
                kills: 1,
                deaths: 3,
                assists: 1,
                creep_score: 82,
            },
        ],
    };
    let ingame_draft = draft_from_live_game(&live, Some(&draft));
    assert_eq!(ingame_draft.local_champion, Some(ChampionId(103)));
    assert_eq!(ingame_draft.ally_bans, vec![ChampionId(238)]);
    assert_eq!(ingame_draft.allies.len(), 1);
    assert_eq!(ingame_draft.enemies.len(), 1);

    // 4. Live LCU actions & full setup sync via DesktopBackend
    let hover_msg = backend
        .champ_select_action(2, ChampionId(103), false)
        .await
        .expect("hover");
    assert!(hover_msg.contains("Hovered"));

    let swap_msg = backend.bench_swap(ChampionId(222)).await.expect("swap");
    assert!(swap_msg.contains("Swapped"));

    let build = backend
        .get_champion_build(ChampionId(103), GameMode::RankedSolo, Some(Role::Mid))
        .await
        .expect("ahri build");
    let sync_msg = backend
        .import_custom_setup(
            ChampionId(103),
            build.runes.clone(),
            Some(build.summoner_spells),
            Some(GameMode::RankedSolo),
            Some(Role::Mid),
            Some(build.items.core.clone()),
        )
        .await
        .expect("full sync");
    assert!(sync_msg.contains("Item set synced"));
}
