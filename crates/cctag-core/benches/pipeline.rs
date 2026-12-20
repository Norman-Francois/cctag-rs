//! Benchmark du pipeline complet sur une image synthétique.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};

fn benchmark_detect(c: &mut Criterion) {
    let image = cctag_core::render_marker_gray(0, 3, 256, 0.15).unwrap();
    let params = cctag_core::Params {
        number_of_multires_layers: 2,
        number_of_processed_multires_layers: 2,
        ..cctag_core::Params::default()
    };
    c.bench_function("detect_256x256", |b| {
        b.iter(|| black_box(cctag_core::detect(black_box(&image), &params).unwrap()))
    });
}

criterion_group!(benches, benchmark_detect);
criterion_main!(benches);
