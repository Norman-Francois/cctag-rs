//! Tests de bout en bout sur un marqueur CCTag synthétique.

use cctag_core::{detect, DetectionStatus, MarkerBank, Params};
use image::{GrayImage, Luma};

/// Dessine un marqueur CCTag conforme à la convention officielle :
/// `r_i = r_outer / ratio`, couronne la plus externe noire (0), alternance
/// noir/blanc vers le centre (disque central blanc 255).
fn draw_marker(bank_id_zero_based: usize, outer_radius: f32) -> GrayImage {
    let bank = MarkerBank::new(3).unwrap();
    let ratios = bank.signature(bank_id_zero_based).unwrap();

    // Rayons du plus grand (externe) au plus petit (interne).
    let mut radii = vec![outer_radius];
    for &ratio in ratios.iter().rev() {
        radii.push(outer_radius / ratio);
    }

    let size = 256u32;
    let cx = 128.0f32;
    let cy = 128.0f32;
    let mut image = GrayImage::from_pixel(size, size, Luma([255]));
    for y in 0..size {
        for x in 0..size {
            let d = (x as f32 - cx).hypot(y as f32 - cy);
            let mut color = 255u8;
            for (idx, &r) in radii.iter().enumerate() {
                if d <= r {
                    color = if idx % 2 == 0 { 0 } else { 255 };
                }
            }
            image.put_pixel(x, y, Luma([color]));
        }
    }
    image
}

fn test_params() -> Params {
    Params {
        number_of_multires_layers: 2,
        number_of_processed_multires_layers: 2,
        ..Params::default()
    }
}

#[test]
fn detects_synthetic_marker_with_exact_id_and_geometry() {
    for target_id in [0usize, 5, 20] {
        let image = draw_marker(target_id, 70.0);
        let markers = detect(&image, &test_params()).unwrap();
        let reliable: Vec<_> = markers
            .iter()
            .filter(|m| m.status == DetectionStatus::Reliable)
            .collect();
        assert_eq!(reliable.len(), 1, "expected 1 marker for id {target_id}");
        let m = reliable[0];
        assert_eq!(m.id, Some(target_id));
        assert!((m.center.x - 128.0).abs() < 0.6, "center.x={}", m.center.x);
        assert!((m.center.y - 128.0).abs() < 0.6, "center.y={}", m.center.y);
        assert_eq!(m.ellipses.len(), 6);
        assert!(m
            .ellipses
            .iter()
            .all(|e| e.a.is_finite() && e.b.is_finite() && e.a > 5.0 && e.b > 5.0));
        let outer = m.ellipses.last().unwrap();
        assert!((outer.a - 70.0).abs() < 1.5, "outer.a={}", outer.a);
    }
}

#[test]
fn detection_is_deterministic() {
    let image = draw_marker(0, 70.0);
    let params = test_params();
    assert_eq!(
        detect(&image, &params).unwrap(),
        detect(&image, &params).unwrap()
    );
}

/// Dessine un marqueur synthétique sur-échantillonné (8×8 par pixel en convention
/// centre de pixel OpenCV `x ± 0.5`) pour mesurer la précision sous-pixel réelle.
fn draw_supersampled_marker(
    bank_id_zero_based: usize,
    cx: f32,
    cy: f32,
    outer_radius: f32,
    tilt_y: f32,
    theta: f32,
) -> GrayImage {
    let bank = MarkerBank::new(3).unwrap();
    let ratios = bank.signature(bank_id_zero_based).unwrap();
    let mut radii = vec![outer_radius];
    for &ratio in ratios.iter().rev() {
        radii.push(outer_radius / ratio);
    }

    let size = 256u32;
    let ss = 8usize;
    let (ct, st) = (theta.cos(), theta.sin());
    let mut image = GrayImage::from_pixel(size, size, Luma([255]));
    for y in 0..size {
        for x in 0..size {
            let mut acc = 0.0f32;
            for sy in 0..ss {
                let oy = (sy as f32 + 0.5) / ss as f32 - 0.5;
                for sx in 0..ss {
                    let ox = (sx as f32 + 0.5) / ss as f32 - 0.5;
                    let dx = (x as f32 + ox) - cx;
                    let dy = (y as f32 + oy) - cy;
                    let u = dx * ct + dy * st;
                    let v = (-dx * st + dy * ct) / tilt_y;
                    let d = u.hypot(v);
                    let mut color = 255.0f32;
                    for (idx, &r) in radii.iter().enumerate() {
                        if d <= r {
                            color = if idx % 2 == 0 { 0.0 } else { 255.0 };
                        }
                    }
                    acc += color;
                }
            }
            let val = (acc / (ss * ss) as f32).round().clamp(0.0, 255.0) as u8;
            image.put_pixel(x, y, Luma([val]));
        }
    }
    image
}

#[test]
fn ground_truth_center_is_accurate_at_level_zero_and_multilevel() {
    let cases = [
        (0usize, 128.0f32, 128.0f32, 70.0f32, 1.0f32, 0.0f32, 0.16f32),
        // À layers=2, L=1 devance très légèrement L=0 sur 1/résidu après
        // `field_descent` exact + rétro-projection S6 sans doublon (err ≈ 0.189 px < 0.20 px).
        (5usize, 128.3f32, 127.7f32, 70.0f32, 1.0f32, 0.0f32, 0.20f32),
        (
            20usize, 128.3f32, 127.7f32, 80.0f32, 0.65f32, 0.4f32, 0.10f32,
        ),
    ];

    for &(id, cx, cy, r_out, tilt_y, theta, max_err) in &cases {
        let img = draw_supersampled_marker(id, cx, cy, r_out, tilt_y, theta);
        for layers in [1usize, 2usize] {
            let params = Params {
                number_of_multires_layers: layers,
                number_of_processed_multires_layers: layers,
                ..Params::default()
            };
            let reliable: Vec<_> = detect(&img, &params)
                .unwrap()
                .into_iter()
                .filter(|m| m.status == DetectionStatus::Reliable)
                .collect();
            assert_eq!(reliable.len(), 1, "id={id} layers={layers}");
            let m = &reliable[0];
            assert_eq!(m.id, Some(id));
            let err = (m.center.x - cx).hypot(m.center.y - cy);
            assert!(
                err < max_err,
                "id={id} layers={layers}: err={err:.4}px >= {max_err}px (center={:?})",
                m.center
            );
        }
    }
}

#[test]
fn parallel_and_batch_match_sequential_bit_for_bit() {
    let img_a = draw_supersampled_marker(0, 128.0, 128.0, 70.0, 1.0, 0.0);
    let img_b = draw_supersampled_marker(20, 128.3, 127.7, 80.0, 0.65, 0.4);

    let seq_params = Params {
        num_threads: Some(1),
        ..Params::default()
    };
    let four_params = Params {
        num_threads: Some(4),
        ..Params::default()
    };
    let auto_params = Params {
        num_threads: None,
        ..Params::default()
    };

    let seq_a = detect(&img_a, &seq_params).unwrap();
    let four_a = detect(&img_a, &four_params).unwrap();
    let auto_a = detect(&img_a, &auto_params).unwrap();
    assert_eq!(seq_a, four_a);
    assert_eq!(seq_a, auto_a);

    let batch_seq = cctag_core::detect_batch(&[&img_a, &img_b], &seq_params).unwrap();
    let batch_auto = cctag_core::detect_batch(&[&img_a, &img_b], &auto_params).unwrap();
    assert_eq!(batch_seq.len(), 2);
    assert_eq!(batch_auto.len(), 2);
    assert_eq!(batch_seq[0].as_ref().unwrap(), &seq_a);
    assert_eq!(batch_auto[0].as_ref().unwrap(), &seq_a);
    assert_eq!(
        batch_seq[1].as_ref().unwrap(),
        batch_auto[1].as_ref().unwrap()
    );
}
