//! Benchmark du pipeline complet sur une image synthétique.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use image::{GrayImage, Luma};

fn benchmark_detect(c: &mut Criterion) {
    let mut image = GrayImage::from_pixel(256, 256, Luma([255]));
    for (i, &radius) in [56i32, 40, 28, 20, 14, 10].iter().enumerate() {
        let color = if i % 2 == 0 { 255 } else { 0 };
        imageproc::drawing::draw_filled_circle_mut(&mut image, (128, 128), radius, Luma([color]));
    }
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
