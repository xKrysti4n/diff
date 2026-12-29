use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use diff_core::{augments::AugmentSynergyEngine, fallback_augments, fallback_catalog};

fn rank_augments(c: &mut Criterion) {
    let catalog = fallback_catalog();
    let ahri = catalog.champions.iter().find(|c| c.key == "Ahri").unwrap();
    let augments = fallback_augments();
    assert!(!augments.is_empty());

    let mut group = c.benchmark_group("augment_ranking");
    group.throughput(Throughput::Elements(augments.len() as u64));
    for (name, champion) in [("no_champion", None), ("ahri", Some(ahri))] {
        group.bench_function(name, |b| {
            b.iter(|| {
                AugmentSynergyEngine::rank_for_champion(black_box(champion), black_box(&augments))
            })
        });
    }
    group.finish();
}

criterion_group!(benches, rank_augments);
criterion_main!(benches);
