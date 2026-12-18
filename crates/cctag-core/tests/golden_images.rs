//! Validation sur les images officielles du dépôt CCTag (phase 7).

use cctag_core::{detect, DetectionStatus, Params};

fn official_image(bytes: &[u8]) -> image::GrayImage {
    image::load_from_memory(bytes).unwrap().to_luma8()
}

fn assert_matches_oracle(image: &image::GrayImage, expected: &[(usize, f32, f32)]) {
    let markers = detect(image, &Params::default()).unwrap();
    let reliable: Vec<_> = markers
        .iter()
        .filter(|m| m.status == DetectionStatus::Reliable)
        .collect();
    assert_eq!(
        reliable.len(),
        expected.len(),
        "nombre de marqueurs fiables inattendu: {:?}",
        reliable
            .iter()
            .map(|m| (m.id, m.center))
            .collect::<Vec<_>>()
    );
    for (m, &(exp_id, exp_x, exp_y)) in reliable.iter().zip(expected) {
        assert_eq!(m.id, Some(exp_id), "ID inattendu");
        let dist = (m.center.x - exp_x).hypot(m.center.y - exp_y);
        assert!(
            dist < 1.0,
            "centre trop éloigné pour id={exp_id}: ({}, {}) vs ({exp_x}, {exp_y}), dist={dist}",
            m.center.x,
            m.center.y
        );
        assert_eq!(m.ellipses.len(), 6);
        assert!(m
            .ellipses
            .iter()
            .all(|e| e.a.is_finite() && e.b.is_finite() && e.a > 1.0 && e.b > 1.0));
    }
}

#[test]
fn official_sample_01_matches_oracle() {
    let image = official_image(include_bytes!("../../../fixtures/golden/01.png"));
    // Référence alicevision/CCTag (IDs 0-based et centres mesurés sur 01.png).
    let expected = [
        (0, 884.78, 812.05),
        (15, 932.14, 963.59),
        (16, 14.88, 416.73),
        (19, 485.82, 480.82),
        (20, 1148.96, 885.66),
    ];
    assert_matches_oracle(&image, &expected);
}

#[test]
fn official_sample_02_matches_oracle() {
    let image = official_image(include_bytes!("../../../fixtures/golden/02.png"));
    // Référence alicevision/CCTag (IDs 0-based et centres mesurés sur 02.png).
    let expected = [
        (6, 1450.03, 666.80),
        (11, 408.46, 782.57),
        (16, 1703.18, 513.92),
        (17, 1476.08, 827.36),
        (22, 785.15, 875.72),
        (25, 947.19, 769.55),
    ];
    assert_matches_oracle(&image, &expected);
}

#[test]
fn golden_parallel_matches_sequential_exactly() {
    let img01 = official_image(include_bytes!("../../../fixtures/golden/01.png"));
    let img02 = official_image(include_bytes!("../../../fixtures/golden/02.png"));

    let seq = Params {
        num_threads: Some(1),
        ..Params::default()
    };
    let four = Params {
        num_threads: Some(4),
        ..Params::default()
    };
    let auto = Params {
        num_threads: None,
        ..Params::default()
    };

    let res01_seq = detect(&img01, &seq).unwrap();
    let res01_four = detect(&img01, &four).unwrap();
    let res01_auto = detect(&img01, &auto).unwrap();
    assert_eq!(res01_seq, res01_four);
    assert_eq!(res01_seq, res01_auto);

    let batch_seq = cctag_core::detect_batch(&[&img01, &img02], &seq).unwrap();
    let batch_auto = cctag_core::detect_batch(&[&img01, &img02], &auto).unwrap();
    assert_eq!(batch_seq[0].as_ref().unwrap(), &res01_seq);
    assert_eq!(batch_auto[0].as_ref().unwrap(), &res01_seq);
    assert_eq!(
        batch_seq[1].as_ref().unwrap(),
        batch_auto[1].as_ref().unwrap()
    );
}
