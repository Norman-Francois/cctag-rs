//! Criterion micro- and macro-benchmarks for `cctag-core`.
//!
//! Image construction stays strictly outside `b.iter` so timings isolate
//! pure S1-S7 detection throughput across small and HD multi-marker scenes.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use image::{GrayImage, Luma};

/// Build a textured multi-marker canvas (using clean markers arranged in a grid)
/// so Canny/voting/linking work across realistic background gradients as well.
fn make_multi_marker_canvas(
    width: u32,
    height: u32,
    n_crowns: usize,
    cols: u32,
    rows: u32,
    margin_ratio: f32,
) -> GrayImage {
    let mut canvas = GrayImage::from_fn(width, height, |x, y| {
        let wave = ((x as f32 * 0.03).sin() * 14.0 + (y as f32 * 0.025).cos() * 14.0) + 215.0;
        Luma([wave.round().clamp(0.0, 255.0) as u8])
    });

    let bank_len = if n_crowns == 3 { 32 } else { 128 };
    let cell_w = width / cols;
    let cell_h = height / rows;
    let tile_size = cell_w.min(cell_h).saturating_sub(24).max(160);

    let mut idx = 0usize;
    for r in 0..rows {
        for c in 0..cols {
            let id = (idx * 5) % bank_len;
            let tile = cctag_core::render_marker_gray(id, n_crowns, tile_size, margin_ratio)
                .expect("valid synthetic tile");
            let ox = c * cell_w + (cell_w - tile_size) / 2;
            let oy = r * cell_h + (cell_h - tile_size) / 2;
            for ty in 0..tile_size {
                for tx in 0..tile_size {
                    canvas.put_pixel(ox + tx, oy + ty, *tile.get_pixel(tx, ty));
                }
            }
            idx += 1;
        }
    }
    canvas
}

fn benchmark_detect(c: &mut Criterion) {
    let img_256 = cctag_core::render_marker_gray(0, 3, 256, 0.15).unwrap();
    let params_256 = cctag_core::Params {
        number_of_multires_layers: 2,
        number_of_processed_multires_layers: 2,
        ..cctag_core::Params::default()
    };
    c.bench_function("detect_256x256_3crowns", |b| {
        b.iter(|| black_box(cctag_core::detect(black_box(&img_256), &params_256).unwrap()))
    });

    let mut group = c.benchmark_group("detect_1080p");
    group.sample_size(20);

    let img_1080p_c3 = make_multi_marker_canvas(1920, 1080, 3, 3, 2, 0.15);
    let params_c3 = cctag_core::Params::three_crowns();
    group.bench_with_input(
        BenchmarkId::new("6_markers_3crowns", "default"),
        &img_1080p_c3,
        |b, img| b.iter(|| black_box(cctag_core::detect(black_box(img), &params_c3).unwrap())),
    );

    let params_loc = cctag_core::Params::localize_only(3);
    group.bench_with_input(
        BenchmarkId::new("6_markers_3crowns", "localize_only"),
        &img_1080p_c3,
        |b, img| b.iter(|| black_box(cctag_core::detect(black_box(img), &params_loc).unwrap())),
    );

    let img_1080p_c4 = make_multi_marker_canvas(1920, 1080, 4, 3, 2, 0.15);
    let params_c4 = cctag_core::Params::four_crowns();
    group.bench_with_input(
        BenchmarkId::new("6_markers_4crowns", "default"),
        &img_1080p_c4,
        |b, img| b.iter(|| black_box(cctag_core::detect(black_box(img), &params_c4).unwrap())),
    );

    group.finish();
}

criterion_group!(benches, benchmark_detect);
criterion_main!(benches);
