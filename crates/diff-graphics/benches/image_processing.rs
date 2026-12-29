use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use diff_graphics::{
    PATYNA_DEFAULT_SEED, PatynaEffects, PatynaPreparedScene, RuneterraRegion, atmosphere,
    dither_hero_splash_bgra, render_region_valley_bgra, render_rift_bgra,
};
use image::{Rgba, RgbaImage};

fn synthetic_splash(width: u32, height: u32) -> RgbaImage {
    let mut img = RgbaImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let r = ((x * 255) / width.max(1)) as u8;
            let g = ((y * 255) / height.max(1)) as u8;
            let b = (((x + y) * 127) / (width + height).max(1)) as u8;
            img.put_pixel(x, y, Rgba([r, g, b, 255]));
        }
    }
    img
}

fn bench_graphics_generation(c: &mut Criterion) {
    let splash = synthetic_splash(608, 358);

    let mut group = c.benchmark_group("image_processing");
    group.sample_size(20);
    group.bench_function("dither_hero_splash_ionia", |b| {
        b.iter(|| {
            dither_hero_splash_bgra(
                black_box(&splash),
                black_box(RuneterraRegion::Ionia),
                black_box([0.5, 0.28]),
                black_box(Some("Ahri")),
            )
        })
    });
    let atmo = atmosphere(13.0);
    group.bench_function("render_rift_panorama_noon", |b| {
        b.iter(|| render_rift_bgra(black_box(&atmo)))
    });
    group.bench_function("patyna_prepare_noon", |b| {
        b.iter(|| PatynaPreparedScene::new(black_box(12.5), black_box(PATYNA_DEFAULT_SEED)))
    });
    let prepared_noon = PatynaPreparedScene::new(12.5, PATYNA_DEFAULT_SEED);
    let mut header_buf = RgbaImage::new(896, 144);
    group.bench_function("patyna_compose_header_frame_noon", |b| {
        b.iter(|| {
            prepared_noon.compose_header_into_bgra(
                black_box(8.0),
                black_box(PatynaEffects::ALL),
                &mut header_buf,
            )
        })
    });
    let prepared_night = PatynaPreparedScene::new(23.0, PATYNA_DEFAULT_SEED);
    let mut anim_strip_buf = RgbaImage::new(960, 164);
    group.bench_function("patyna_compose_anim_strip_noon", |b| {
        b.iter(|| {
            prepared_noon.compose_anim_strip_into_bgra(
                black_box(8.0),
                black_box(PatynaEffects::ALL),
                &mut anim_strip_buf,
            )
        })
    });
    group.bench_function("patyna_render_full_backdrop_night", |b| {
        b.iter(|| prepared_night.render_full_backdrop_bgra(black_box(PatynaEffects::ALL)))
    });
    group.bench_function("patyna_compose_header_frame_night", |b| {
        b.iter(|| {
            prepared_night.compose_header_into_bgra(
                black_box(8.0),
                black_box(PatynaEffects::ALL),
                &mut header_buf,
            )
        })
    });
    group.bench_function("patyna_render_valley_night", |b| {
        b.iter(|| {
            prepared_night.render_valley_bgra(
                black_box(false),
                black_box(8.0),
                black_box(PatynaEffects::ALL),
            )
        })
    });
    group.bench_function("render_region_valley_ionia", |b| {
        b.iter(|| render_region_valley_bgra(black_box(RuneterraRegion::Ionia), black_box(false)))
    });
    group.finish();
}

criterion_group!(benches, bench_graphics_generation);
criterion_main!(benches);
