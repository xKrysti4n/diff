use super::*;
use crate::state::WindowBounds;
use diff_types::{
    AppPhase, AugmentId, AugmentRarity, ChampionId, OverlayAugmentEntry, OverlayChampRankEntry,
    OverlayTopAugment, Tier,
};
use egui::{Pos2, Rect, Vec2};

fn fixture(game: bool, width: f32, height: f32) -> OverlayState {
    let win = WindowBounds {
        left: 0.,
        top: 0.,
        width,
        height,
        foreground: true,
    };
    let mut state = OverlayState::default();
    state.payload.snapshot.mock_mode = false;
    if game {
        state.payload.snapshot.phase = AppPhase::InGame;
        state.league_game_bounds = Some(win);
        for (i, (tier, score)) in [(Tier::SPlus, 84.9), (Tier::B, 41.3), (Tier::A, 57.2)]
            .into_iter()
            .enumerate()
        {
            let id = AugmentId(i as u32);
            state.live_detected_slots.push(Some(id));
            state.payload.augments.push(OverlayAugmentEntry {
                id,
                name: String::new(),
                aliases: vec![],
                rarity: AugmentRarity::Gold,
                tier,
                score,
                win_rate: 50.,
                pick_rate: 0.,
                delta_pp: 0.,
                rarity_rank: 0,
                rarity_total: 0,
                games: 500,
                low_sample: i == 1,
                verdict: None,
                build_direction: None,
                combo_with: vec![],
                synergy_note: None,
                detected_now: true,
            });
        }
    } else {
        state.payload.snapshot.phase = AppPhase::ChampSelect;
        state.league_client_bounds = Some(win);
        let mut champ = OverlayChampRankEntry {
            champion_id: ChampionId(1),
            name: "Tristana".into(),
            tier: Tier::A,
            win_rate: 50.9,
            rank: 40,
            total_champs: 170,
            is_local: true,
            delta_vs_local_pp: 0.,
            role_tag: None,
            top_augments: [
                ("DOOM", 60.3),
                ("Ulepszenie Ostrza Nieskończoności", 55.3),
                ("Sonata", 54.6),
            ]
            .into_iter()
            .map(|(name, win_rate)| OverlayTopAugment {
                name: name.into(),
                rarity: AugmentRarity::Gold,
                win_rate,
            })
            .collect(),
        };
        state.payload.champ_select_allies.push(champ.clone());
        champ.is_local = false;
        champ.win_rate = 51.7;
        state.payload.champ_select_bench.push(champ);
        state.payload.team_damage_profile = Some([10., 85., 5.]);
    }
    state
}

#[test]
fn hud_stays_inside_card_footers_and_client_rail_at_physical_dpi() {
    for (game, w, h) in [
        (true, 1920, 1080),
        (true, 1280, 720),
        (true, 2560, 1080),
        (false, 1280, 720),
        (false, 1600, 900),
    ] {
        for dpi in [1.0, 1.25, 1.5] {
            let ctx = egui::Context::default();
            configure_theme(&ctx);
            ctx.set_pixels_per_point(dpi);
            let mut state = fixture(game, w as f32, h as f32);
            if !game && w == 1600 {
                let mut ally = state.payload.champ_select_allies[0].clone();
                ally.is_local = false;
                ally.name = "Long champion name".into();
                state.payload.champ_select_allies.extend(vec![ally; 4]);
                state.payload.comp_warnings.push("Heavy AP (85%)".into());
            }
            let mut cards = augment_cards_widget::AugmentCardsWidget::default();
            let mut lobby = champ_select_widget::ChampSelectWidget::default();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(w as f32, h as f32) / dpi,
                )),
                ..Default::default()
            };
            let mut out = ctx.run_pass(input.clone(), |ctx| {
                cards.ui(ctx, &mut state);
                lobby.ui(ctx, &mut state);
            });
            out.append(ctx.run_pass(input, |ctx| {
                cards.ui(ctx, &mut state);
                lobby.ui(ctx, &mut state);
            }));
            assert_eq!(out.pixels_per_point, dpi);
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            out.textures_delta.clear();
            assert!(!jobs.is_empty());
            for job in &jobs {
                let egui::epaint::Primitive::Mesh(mesh) = &job.primitive else {
                    continue;
                };
                for v in &mesh.vertices {
                    let x = v.pos.x * dpi / w as f32;
                    let y = v.pos.y * dpi / h as f32;
                    if game {
                        assert!((0.53..0.648).contains(&y), "{x} {y} {dpi}");
                        let dx = (x - 0.5) * w as f32 / h as f32;
                        assert!(
                            [-0.341, 0., 0.341]
                                .iter()
                                .any(|center| (dx - center).abs() < 0.12)
                        );
                    } else {
                        assert!(
                            (x > 0.78 && x <= 1.001 && y < 0.85)
                                || (x > 0.27 && x < 0.32 && y < 0.09),
                            "{x} {y}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_recognized_card_animates_even_without_a_top_pick() {
    let ctx = egui::Context::default();
    configure_theme(&ctx);
    let mut state = fixture(true, 1920., 1080.);
    state.payload.augments[0].score = 55.;
    let mut cards = augment_cards_widget::AugmentCardsWidget::default();
    let mut frames = |time| {
        let input = egui::RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1920., 1080.))),
            ..Default::default()
        };
        let mut output = ctx.run_pass(input, |ctx| cards.ui(ctx, &mut state));
        output.textures_delta.clear();
        ctx.tessellate(output.shapes, output.pixels_per_point)
            .into_iter()
            .filter_map(|job| {
                let egui::epaint::Primitive::Mesh(mesh) = job.primitive else {
                    return None;
                };
                (mesh.texture_id != egui::TextureId::default()).then_some(mesh.texture_id)
            })
            .collect::<Vec<_>>()
    };
    let first = frames(0.);
    let second = frames(0.1);
    assert_eq!(first.len(), 3);
    assert_eq!(second.len(), 3);
    assert!(first.iter().zip(second).all(|(a, b)| *a != b));
}

#[test]
fn dither_clears_the_gold_bevel_in_every_frame() {
    let ctx = egui::Context::default();
    let mut cache = dither::DitherTextureCache::default();
    for tier in [Tier::SPlus, Tier::S, Tier::A, Tier::B, Tier::C, Tier::D] {
        let height = dither::CARD_WIDTH * dither::tier_visual(tier).card_height_ratio;
        for frame in 0..dither::DITHER_FRAMES {
            let mut id = egui::TextureId::default();
            let mut out = ctx.run_pass(Default::default(), |ctx| {
                id = cache.card_texture(ctx, tier, frame).id();
            });
            let egui::ImageData::Color(image) = &out.textures_delta.set[&id][0].image;
            let (w, h) = (image.width(), image.height());
            let px_w = dither::CARD_WIDTH / w as f32;
            let px_h = height / h as f32;
            let mut clear = true;
            let mut wide = false;
            let mut fills_notch = false;
            for (i, pixel) in image.pixels().iter().enumerate() {
                if pixel.a() == 0 {
                    continue;
                }
                let x = i % w;
                let y = i / w;
                let nx = (x as f32 + 0.5) / w as f32;
                let ax_outer = (nx - 0.5).abs() * dither::CARD_WIDTH + 0.5 * px_w;
                let above_bottom = (h - 1 - y) as f32 * px_h;
                clear &= dither::card_interior_clearance(ax_outer, above_bottom) >= 0.0;
                let min_wide = match tier {
                    Tier::C | Tier::D => 95.0,
                    _ => 110.0,
                };
                wide |= ax_outer > min_wide;
                fills_notch |= above_bottom < 7.0;
            }
            out.textures_delta.clear();
            assert!(
                clear && wide && fills_notch,
                "{tier:?}, frame {frame}: clear={clear} wide={wide} fills_notch={fills_notch}"
            );
        }
    }
}
