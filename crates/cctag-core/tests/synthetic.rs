//! Tests de bout en bout sur un marqueur CCTag synthétique.

use cctag_core::{detect, MarkerBank, Params};
use image::{GrayImage, Luma};

/// Dessine un marqueur dont les rapports de rayons sont ceux de la banque.
fn draw_marker(bank_id: usize) -> GrayImage {
    let bank = MarkerBank::new(3).unwrap();
    let ratios = bank.signature(bank_id - 1).unwrap();
    let mut radii = vec![4.0f32];
    for &ratio in ratios.iter().rev() {
        let next = *radii.last().unwrap() * ratio;
        radii.push(next);
    }

    let mut image = GrayImage::from_pixel(128, 128, Luma([255]));
    // Du plus grand disque au plus petit pour ne pas recouvrir les anneaux.
    for (i, &radius) in radii.iter().enumerate().rev() {
        let color = if i % 2 == 0 { 0 } else { 255 };
        imageproc::drawing::draw_filled_circle_mut(
            &mut image,
            (64, 64),
            radius.round() as i32,
            Luma([color]),
        );
    }
    image
}

fn test_params() -> Params {
    let mut params = Params::default();
    params.number_of_multires_layers = 1;
    params.number_of_processed_multires_layers = 1;
    params.min_points_segment_candidate = 3;
    params.min_votes_to_select_candidate = 2;
    params.thr_gradient_mag_in_vote = 500;
    params
}

#[test]
fn detects_synthetic_marker() {
    let image = draw_marker(1);
    let markers = detect(&image, &test_params()).unwrap();
    assert!(
        !markers.is_empty(),
        "aucun marqueur détecté sur l'image synthétique"
    );
    assert!(markers.iter().all(|m| !m.ellipses.is_empty()));
    assert!(markers
        .iter()
        .all(|m| m.center.x.is_finite() && m.center.y.is_finite()));
}

#[test]
fn detection_is_deterministic() {
    let image = draw_marker(1);
    let params = test_params();
    assert_eq!(
        detect(&image, &params).unwrap(),
        detect(&image, &params).unwrap()
    );
}
