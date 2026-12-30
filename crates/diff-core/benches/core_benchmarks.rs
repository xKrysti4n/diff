use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use diff_core::augments::{IconHashDetector, RgbaImageCrop, dhash_64};
use diff_core::{DraftEngine, LocalJsonMetaProvider, MetaDataProvider, fallback_catalog};
use diff_types::{
    AugmentId, ChampionId, DraftSessionPhase, DraftSlot, DraftState, GameMode, RankTier, Role,
    TierListFilter,
};

fn build_synthetic_icon(seed: u8, width: u32, height: u32) -> RgbaImageCrop {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let r = (x as u8).wrapping_mul(seed).wrapping_add(y as u8);
            let g = (y as u8).wrapping_mul(13).wrapping_add(seed);
            let b = (x as u8 ^ y as u8).wrapping_add(seed.wrapping_mul(3));
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    RgbaImageCrop {
        width,
        height,
        pixels,
    }
}

fn bench_draft_scoring(c: &mut Criterion) {
    let catalog = fallback_catalog();
    let draft = DraftState {
        mode: GameMode::RankedSolo,
        allies: vec![
            DraftSlot {
                cell_id: 0,
                champion_id: Some(ChampionId(266)),
                assigned_role: Some(Role::Top),
                is_local_player: false,
                completed: true,
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 1,
                champion_id: Some(ChampionId(234)),
                assigned_role: Some(Role::Jungle),
                is_local_player: false,
                completed: true,
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 2,
                champion_id: None,
                assigned_role: Some(Role::Mid),
                is_local_player: true,
                completed: false,
                is_acting: true,
                is_hovering: false,
            },
        ],
        enemies: vec![
            DraftSlot {
                cell_id: 5,
                champion_id: Some(ChampionId(122)),
                assigned_role: Some(Role::Top),
                is_local_player: false,
                completed: true,
                is_acting: false,
                is_hovering: false,
            },
            DraftSlot {
                cell_id: 6,
                champion_id: Some(ChampionId(111)),
                assigned_role: Some(Role::Support),
                is_local_player: false,
                completed: true,
                is_acting: false,
                is_hovering: false,
            },
        ],
        ally_bans: vec![ChampionId(238), ChampionId(157)],
        enemy_bans: vec![ChampionId(222)],
        bench_champions: vec![],
        local_champion: None,
        win_probability: None,
        ally_damage: None,
        recommendations: vec![],
        session_phase: DraftSessionPhase::Picking,
        local_action_id: None,
        local_action_type: None,
        local_action_in_progress: true,
        phase_time_left_ms: None,
    };
    let pool = [ChampionId(103), ChampionId(61), ChampionId(517)];

    let mut group = c.benchmark_group("draft_scoring");
    group.bench_function("analyze_ranked_mid", |b| {
        b.iter(|| {
            DraftEngine::analyze(
                black_box(&draft),
                black_box(&catalog),
                black_box(&pool),
                black_box(Some(Role::Mid)),
            )
        })
    });
    group.finish();
}

fn bench_perceptual_hash(c: &mut Criterion) {
    let icon_64 = build_synthetic_icon(17, 64, 64);
    let mut detector = IconHashDetector::new(10);
    for i in 0..225u32 {
        let crop = build_synthetic_icon((i as u8).wrapping_mul(7).wrapping_add(3), 32, 32);
        detector.register_icon(AugmentId(9000 + i), &crop);
    }
    let query = build_synthetic_icon(17u8.wrapping_mul(7).wrapping_add(3), 64, 64);

    let mut group = c.benchmark_group("perceptual_hash");
    group.bench_function("dhash_64_64x64", |b| {
        b.iter(|| dhash_64(black_box(&icon_64)))
    });
    group.bench_function("match_single_225_catalog", |b| {
        b.iter(|| detector.match_single(black_box(&query)))
    });
    group.finish();
}

fn bench_champion_builds_and_tierlist(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("tokio bench runtime");
    let provider = LocalJsonMetaProvider::new();
    let filter_all = TierListFilter {
        mode: GameMode::RankedSolo,
        role: None,
        rank: RankTier::EmeraldPlus,
        search: None,
    };
    let filter_mid = TierListFilter {
        mode: GameMode::RankedSolo,
        role: Some(Role::Mid),
        rank: RankTier::EmeraldPlus,
        search: None,
    };

    let mut group = c.benchmark_group("meta_queries");
    group.bench_function("champion_build_ahri_ranked", |b| {
        b.iter(|| {
            rt.block_on(provider.get_champion_build(
                black_box(ChampionId(103)),
                black_box(GameMode::RankedSolo),
                black_box(Some(Role::Mid)),
                black_box("15.24.1"),
            ))
            .unwrap()
        })
    });
    group.bench_function("tier_list_ranked_all", |b| {
        b.iter(|| {
            rt.block_on(provider.get_tier_list(black_box(&filter_all)))
                .unwrap()
        })
    });
    group.bench_function("tier_list_ranked_mid", |b| {
        b.iter(|| {
            rt.block_on(provider.get_tier_list(black_box(&filter_mid)))
                .unwrap()
        })
    });
    group.finish();
}

fn normalize_champion_search(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn bench_search_and_sorting(c: &mut Criterion) {
    let catalog = fallback_catalog();
    let names: Vec<&str> = catalog
        .champions
        .iter()
        .map(|ch| ch.name.as_str())
        .collect();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("tokio bench runtime");
    let provider = LocalJsonMetaProvider::new();
    let base_entries = rt
        .block_on(provider.get_tier_list(&TierListFilter {
            mode: GameMode::RankedSolo,
            role: None,
            rank: RankTier::EmeraldPlus,
            search: None,
        }))
        .unwrap();

    let mut group = c.benchmark_group("tierlist_derived");
    group.throughput(Throughput::Elements(names.len() as u64));
    group.bench_function("normalize_champion_names", |b| {
        b.iter(|| {
            names
                .iter()
                .map(|n| normalize_champion_search(black_box(n)))
                .collect::<Vec<_>>()
        })
    });
    group.bench_function("filter_and_sort_tierlist", |b| {
        b.iter(|| {
            let mut entries = base_entries.clone();
            entries.retain(|e| e.win_rate >= black_box(50.0));
            entries.sort_by(|a, b| {
                a.tier
                    .cmp(&b.tier)
                    .then_with(|| b.win_rate.total_cmp(&a.win_rate))
            });
            entries
        })
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_draft_scoring,
    bench_perceptual_hash,
    bench_champion_builds_and_tierlist,
    bench_search_and_sorting
);
criterion_main!(benches);
