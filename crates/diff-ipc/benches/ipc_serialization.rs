use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use diff_ipc::{IpcMessage, UiRequest, UiResponse, UiWireMessage};
use diff_types::{
    AppPhase, AugmentId, AugmentRarity, ItemId, OverlayAugmentEntry, OverlayCommand,
    OverlayItemEntry, OverlayPayload, RankTier, Role, SkillKey, StateSnapshot, Tier, TierListEntry,
    TierListFilter,
};

fn sample_overlay_payload() -> OverlayPayload {
    OverlayPayload {
        snapshot: StateSnapshot {
            patch: "15.24.1".into(),
            phase: AppPhase::InGame,
            mock_mode: false,
            draft: None,
            live_game: None,
        },
        champion_name: Some("Ahri".into()),
        champion_win_rate: Some(52.8),
        skill_order: vec![
            SkillKey::Q,
            SkillKey::E,
            SkillKey::W,
            SkillKey::Q,
            SkillKey::Q,
            SkillKey::R,
        ],
        next_items: (0..6)
            .map(|i| OverlayItemEntry {
                id: ItemId(3000 + i),
                name: format!("Item {i}"),
                gold: 3000,
                owned: i < 2,
            })
            .collect(),
        augments: (0..24)
            .map(|i| OverlayAugmentEntry {
                id: AugmentId(9000 + i),
                name: format!("Augment {i}"),
                aliases: vec![format!("Alias {i}")],
                rarity: AugmentRarity::Prismatic,
                tier: Tier::S,
                win_rate: 56.2,
                pick_rate: 9.4,
                score: 82.4,
                delta_pp: 6.2,
                rarity_rank: i + 1,
                rarity_total: 24,
                games: 12_500,
                low_sample: false,
                verdict: None,
                build_direction: None,
                combo_with: vec![],
                synergy_note: Some("Strong AP scaling".into()),
                detected_now: i < 3,
            })
            .collect(),
        champ_select_allies: vec![],
        champ_select_bench: vec![],
        team_damage_profile: Some([45.0, 50.0, 5.0]),
        comp_warnings: vec![],
        selected_augments: vec![],
        adaptive_build_augment: Some("Jeweled Gauntlet".into()),
    }
}

fn bench_ipc_codec(c: &mut Criterion) {
    let hud_msg = IpcMessage::Command(OverlayCommand::SyncPayload(Box::new(
        sample_overlay_payload(),
    )));
    let hud_json = serde_json::to_vec(&hud_msg).unwrap();

    let ui_req = UiWireMessage::Request {
        id: 42,
        request: UiRequest::GetTierList(TierListFilter {
            mode: diff_types::GameMode::RankedSolo,
            role: Some(Role::Mid),
            rank: RankTier::EmeraldPlus,
            search: Some("ahri".into()),
        }),
    };
    let ui_resp = UiWireMessage::Response {
        id: 42,
        result: Ok(UiResponse::TierList(
            (0..50)
                .map(|i| TierListEntry {
                    champion_id: diff_types::ChampionId(100 + i),
                    role: Some(Role::Mid),
                    tier: Tier::S,
                    win_rate: 52.1,
                    pick_rate: 7.4,
                    ban_rate: 5.2,
                    matches: 24_000,
                    counters: vec![diff_types::ChampionId(1), diff_types::ChampionId(2)],
                    trend: 1,
                })
                .collect(),
        )),
    };
    let ui_resp_json = serde_json::to_vec(&ui_resp).unwrap();

    let mut group = c.benchmark_group("ipc_serialization");
    group.bench_function("hud_payload_serialize", |b| {
        b.iter(|| serde_json::to_vec(black_box(&hud_msg)).unwrap())
    });
    group.bench_function("hud_payload_deserialize", |b| {
        b.iter(|| serde_json::from_slice::<IpcMessage>(black_box(&hud_json)).unwrap())
    });
    group.bench_function("ui_request_serialize", |b| {
        b.iter(|| serde_json::to_vec(black_box(&ui_req)).unwrap())
    });
    group.bench_function("ui_tierlist_response_serialize", |b| {
        b.iter(|| serde_json::to_vec(black_box(&ui_resp)).unwrap())
    });
    group.bench_function("ui_tierlist_response_deserialize", |b| {
        b.iter(|| serde_json::from_slice::<UiWireMessage>(black_box(&ui_resp_json)).unwrap())
    });
    group.finish();
}

criterion_group!(benches, bench_ipc_codec);
criterion_main!(benches);
