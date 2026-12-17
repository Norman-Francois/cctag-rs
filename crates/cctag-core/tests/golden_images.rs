//! Validation sur les images officielles du dépôt CCTag (phase 7).

use cctag_core::{detect, Params};

fn official_image(bytes: &[u8]) -> image::GrayImage {
    image::load_from_memory(bytes).unwrap().to_luma8()
}

fn params() -> Params {
    let mut params = Params::default();
    params.number_of_multires_layers = 2;
    params.number_of_processed_multires_layers = 2;
    params
}

fn assert_valid(image: &image::GrayImage) {
    let markers = detect(image, &params()).unwrap();
    for marker in &markers {
        assert!(marker.center.x.is_finite() && marker.center.y.is_finite());
        assert!(!marker.ellipses.is_empty());
        assert!(marker.ellipses.iter().all(|ellipse| {
            ellipse.a.is_finite() && ellipse.b.is_finite() && ellipse.a > 0.0 && ellipse.b > 0.0
        }));
    }
}

#[test]
fn official_sample_01_is_processed() {
    let image = official_image(include_bytes!("../../../fixtures/golden/01.png"));
    assert_valid(&image);
}

#[test]
fn official_sample_02_is_processed() {
    let image = official_image(include_bytes!("../../../fixtures/golden/02.png"));
    assert_valid(&image);
}
