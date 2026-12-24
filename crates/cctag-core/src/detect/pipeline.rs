//! Orchestration des étapes S1–S7.

use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::geom::{Ellipse, Point2};
use crate::imaging::{canny, EdgePointCollection, Pyramid};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

use super::assemble::{finalize_level_markers_with_rng, LevelMarker};
use super::fitting::Pcg32;
use super::flow::build_candidates_with_rng;
use super::reproject::refine_outer_ellipse;
use super::vote::vote;
use crate::identify::{identify_prepared, OuterPoint, PreparedMarker};

/// Test `CCTag::isEqual` (`CCTag.cpp:41-58`).
///
/// En Rust `a >= b` (ADR-0007), donc le demi-grand axe est `a`
/// (équivalent à `b()` du C++ où l'axe majeur est aligné sur `y`).
fn markers_equal(a: &DetectedMarker, b: &DetectedMarker) -> bool {
    let outer_a = match a.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let outer_b = match b.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let center_a = Ellipse::circle(outer_a.center, outer_a.a * 0.5).unwrap_or(*outer_a);
    let center_b = Ellipse::circle(outer_b.center, outer_b.a * 0.5).unwrap_or(*outer_b);
    center_a.is_in_ellipse(outer_b.center) || center_b.is_in_ellipse(outer_a.center)
}

/// Port exact de `Multiresolution.cpp::update`.
///
/// Lorsque `deduplicate_unidentified` est `true` (mode localisation seule,
/// `!params.do_identification`), les marqueurs `Unidentified` qui se recouvrent
/// entre niveaux de pyramide sont également dédupliqués en conservant la
/// meilleure qualité.
fn update_markers(
    dst: &mut Vec<DetectedMarker>,
    marker_to_add: DetectedMarker,
    deduplicate_unidentified: bool,
) {
    let mut flag = false;
    for current in dst.iter_mut() {
        let same_dedup_status = (current.status == DetectionStatus::Reliable
            && marker_to_add.status == DetectionStatus::Reliable)
            || (deduplicate_unidentified
                && current.status == DetectionStatus::Unidentified
                && marker_to_add.status == DetectionStatus::Unidentified);
        if same_dedup_status && markers_equal(current, &marker_to_add) {
            if marker_to_add.quality > current.quality {
                *current = marker_to_add.clone();
            }
            flag = true;
        }
    }
    if !flag {
        dst.push(marker_to_add);
    }
}

struct LevelCandidate {
    marker: LevelMarker,
    fallback_outer_points: Vec<OuterPoint>,
}

fn prepare_marker(
    candidate: LevelCandidate,
    level0: &EdgePointCollection,
    rng: &mut Pcg32,
) -> Option<PreparedMarker> {
    let level_marker = candidate.marker;
    let mut ellipse = level_marker.rescaled_outer_ellipse;
    let mut center_img = level_marker.center_img;

    let refined = if level_marker.pyramid_level > 0 {
        refine_outer_ellipse(level0, &ellipse, level_marker.scale, rng)
    } else {
        None
    };

    // En C++ (`Multiresolution.cpp:346-395`), si la rétro-projection S6 échoue,
    // le marqueur est conservé avec son ellipse rescalée et ses points d'origine.
    let outer_points: Vec<OuterPoint> = if let Some((refined_ellipse, filtered_ids)) = refined {
        ellipse = refined_ellipse;
        center_img = center_img * level_marker.scale;
        filtered_ids
            .iter()
            .map(|&id| {
                let p = level0.get(id);
                OuterPoint {
                    pos: Point2::new(p.x, p.y),
                    grad: Point2::new(p.gx, p.gy),
                }
            })
            .collect()
    } else if level_marker.pyramid_level > 0 {
        center_img = center_img * level_marker.scale;
        if let Ok(unshifted) = Ellipse::new(
            center_img,
            level_marker.outer_ellipse.a * level_marker.scale,
            level_marker.outer_ellipse.b * level_marker.scale,
            level_marker.outer_ellipse.angle,
        ) {
            ellipse = unshifted;
        }
        candidate
            .fallback_outer_points
            .into_iter()
            .map(|p| OuterPoint {
                pos: p.pos * level_marker.scale,
                grad: p.grad,
            })
            .collect()
    } else {
        candidate.fallback_outer_points
    };

    if outer_points.len() < 5 {
        return None;
    }

    Some(PreparedMarker {
        ellipse,
        initial_center: center_img,
        outer_points,
        quality: level_marker.quality2,
        scale: level_marker.scale,
    })
}

/// Runs the full S1–S7 detection pipeline on `image` with the given `params` and `bank`.
pub fn detect_pipeline(
    image: &GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    crate::parallel::run_with_threads(params.num_threads, || {
        detect_pipeline_in_pool(image, params, bank)
    })
}

/// Exécute le pipeline dans le pool Rayon déjà installé (évite les pools imbriqués en batch).
pub(crate) fn detect_pipeline_in_pool(
    image: &GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    let pyramid = Pyramid::build(image, params)?;
    let processed = pyramid.processed_levels(params).len();
    let mut rng = Pcg32::new(params.seed);

    // Traitement niveau par niveau (du plus grossier au plus fin) : évite de
    // conserver simultanément les EdgeMap et EdgePointCollection de tous les niveaux.
    let mut level0_collection: Option<EdgePointCollection> = None;
    let mut level_candidates: Vec<LevelCandidate> = Vec::new();

    for level_index in (0..processed).rev() {
        let level = pyramid.level(level_index);
        if level.image.width() < 3 || level.image.height() < 3 {
            if level_index == 0 {
                level0_collection = Some(EdgePointCollection::from_points(
                    level.image.width(),
                    level.image.height(),
                    Vec::new(),
                ));
            }
            continue;
        }
        let map = canny(&level.image, params)?;
        let mut collection = EdgePointCollection::from_edge_map(&map, params.max_edges);
        if !collection.is_empty() {
            let vote_result = vote(&mut collection, &map, params);
            drop(map);
            if !vote_result.seeds.is_empty() {
                if let Ok(candidates) =
                    build_candidates_with_rng(&mut collection, &vote_result, params, &mut rng)
                {
                    let lm = finalize_level_markers_with_rng(
                        &candidates,
                        &collection,
                        &vote_result,
                        params,
                        level.level,
                        level.scale,
                        &mut rng,
                    );
                    for marker in lm {
                        let fallback_outer_points = marker
                            .rings
                            .last()
                            .map(|ring| {
                                ring.iter()
                                    .map(|&id| {
                                        let p = collection.get(id);
                                        OuterPoint {
                                            pos: Point2::new(p.x, p.y),
                                            grad: Point2::new(p.gx, p.gy),
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        level_candidates.push(LevelCandidate {
                            marker,
                            fallback_outer_points,
                        });
                    }
                }
            }
        } else {
            drop(map);
        }

        if level_index == 0 {
            level0_collection = Some(collection);
        }
    }
    drop(pyramid);

    let level0 =
        level0_collection.ok_or_else(|| CctagError::InvalidImage("niveau 0 absent".into()))?;

    // S6 : rétro-projection séquentielle pour préserver exactement le flux Pcg32.
    let mut prepared_markers = Vec::with_capacity(level_candidates.len());
    for candidate in level_candidates {
        let pyramid_level = candidate.marker.pyramid_level;
        let scale = candidate.marker.scale;
        let quality2 = candidate.marker.quality2;
        if let Some(prepared) = prepare_marker(candidate, &level0, &mut rng) {
            prepared_markers.push((pyramid_level, scale, quality2, prepared));
        }
    }
    drop(level0);

    // S7 : identification pure en lecture seule, parallélisable à l'identique.
    let identify_one =
        |(pyramid_level, scale, quality2, prepared): &(usize, f32, f32, PreparedMarker)| {
            let mut marker = if params.do_identification {
                identify_prepared(prepared, image, bank, params).ok()?
            } else {
                DetectedMarker {
                    id: None,
                    center: prepared.initial_center,
                    ellipses: vec![prepared.ellipse],
                    homography: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    pyramid_level: *pyramid_level,
                    scale: *scale,
                    quality: *quality2,
                    status: DetectionStatus::Unidentified,
                }
            };
            marker.pyramid_level = *pyramid_level;
            marker.scale = *scale;
            Some(marker)
        };

    let markers: Vec<DetectedMarker> = {
        #[cfg(feature = "parallel")]
        if params.use_parallel() {
            use rayon::prelude::*;
            prepared_markers
                .par_iter()
                .filter_map(identify_one)
                .collect()
        } else {
            prepared_markers.iter().filter_map(identify_one).collect()
        }
        #[cfg(not(feature = "parallel"))]
        {
            prepared_markers.iter().filter_map(identify_one).collect()
        }
    };

    let deduplicate_unidentified = !params.do_identification;
    let mut prelim = Vec::with_capacity(markers.len());
    for marker in markers {
        update_markers(&mut prelim, marker, deduplicate_unidentified);
    }
    let mut final_markers = Vec::with_capacity(prelim.len());
    for marker in prelim {
        update_markers(&mut final_markers, marker, deduplicate_unidentified);
    }
    final_markers.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then(a.center.x.total_cmp(&b.center.x))
            .then(a.center.y.total_cmp(&b.center.y))
    });

    if final_markers.iter().any(|m| m.ellipses.is_empty()) {
        return Err(CctagError::Identification("ellipse manquante".into()));
    }
    Ok(final_markers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_marker(id: usize, x: f32, y: f32, a: f32, quality: f32) -> DetectedMarker {
        DetectedMarker {
            id: Some(id),
            center: Point2::new(x, y),
            ellipses: vec![Ellipse::circle(Point2::new(x, y), a).unwrap()],
            homography: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            pyramid_level: 0,
            scale: 1.0,
            quality,
            status: DetectionStatus::Reliable,
        }
    }

    #[test]
    fn update_markers_deduplicates_non_adjacent_overlaps() {
        let input = vec![
            dummy_marker(1, 100.0, 100.0, 20.0, 0.5),
            dummy_marker(2, 300.0, 300.0, 20.0, 0.8),
            dummy_marker(1, 101.0, 100.0, 20.0, 1.2),
        ];
        let mut prelim = Vec::new();
        for m in input {
            update_markers(&mut prelim, m, false);
        }
        assert_eq!(prelim.len(), 2);
        assert!((prelim[0].quality - 1.2).abs() < 1e-6);
        assert!((prelim[0].center.x - 101.0).abs() < 1e-6);
    }

    #[test]
    fn update_markers_keeps_unidentified_duplicates_when_identification_enabled() {
        let mut a = dummy_marker(1, 100.0, 100.0, 20.0, 0.5);
        a.id = None;
        a.status = DetectionStatus::Unidentified;
        let mut b = dummy_marker(2, 101.0, 100.0, 20.0, 1.2);
        b.id = None;
        b.status = DetectionStatus::Unidentified;

        let mut keep_both = Vec::new();
        update_markers(&mut keep_both, a.clone(), false);
        update_markers(&mut keep_both, b.clone(), false);
        assert_eq!(keep_both.len(), 2);

        let mut dedup = Vec::new();
        update_markers(&mut dedup, a, true);
        update_markers(&mut dedup, b, true);
        assert_eq!(dedup.len(), 1);
        assert!((dedup[0].quality - 1.2).abs() < 1e-6);
    }

    #[test]
    fn prepare_marker_scales_fallback_points_and_center_when_refinement_fails() {
        let level_center = Point2::new(25.0, 30.0);
        let scale = 2.0;
        let fallback_outer_points: Vec<OuterPoint> = (0..6)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 6.0;
                OuterPoint {
                    pos: Point2::new(
                        level_center.x + 10.0 * angle.cos(),
                        level_center.y + 10.0 * angle.sin(),
                    ),
                    grad: Point2::new(angle.cos(), angle.sin()),
                }
            })
            .collect();
        let expected_positions: Vec<Point2> = fallback_outer_points
            .iter()
            .map(|p| p.pos * scale)
            .collect();
        let expected_grads: Vec<Point2> = fallback_outer_points.iter().map(|p| p.grad).collect();

        let shifted_center = Point2::new(level_center.x + 0.5, level_center.y + 0.5);
        let candidate = LevelCandidate {
            marker: LevelMarker {
                center_img: level_center,
                outer_ellipse: Ellipse::circle(shifted_center, 10.0).unwrap(),
                rescaled_outer_ellipse: Ellipse::circle(shifted_center * scale, 10.0 * scale)
                    .unwrap(),
                rings: Vec::new(),
                quality2: 100.0,
                pyramid_level: 1,
                scale,
            },
            fallback_outer_points,
        };
        let empty_level0 = EdgePointCollection::from_points(128, 128, Vec::new());
        let mut rng = Pcg32::new(42);
        let prepared = prepare_marker(candidate, &empty_level0, &mut rng).unwrap();

        assert!((prepared.initial_center.x - level_center.x * scale).abs() < 1e-5);
        assert!((prepared.initial_center.y - level_center.y * scale).abs() < 1e-5);
        assert!((prepared.ellipse.center.x - level_center.x * scale).abs() < 1e-5);
        assert!((prepared.ellipse.center.y - level_center.y * scale).abs() < 1e-5);
        assert_eq!(prepared.outer_points.len(), expected_positions.len());
        for (i, pt) in prepared.outer_points.iter().enumerate() {
            assert!((pt.pos.x - expected_positions[i].x).abs() < 1e-5);
            assert!((pt.pos.y - expected_positions[i].y).abs() < 1e-5);
            assert!((pt.grad.x - expected_grads[i].x).abs() < 1e-5);
            assert!((pt.grad.y - expected_grads[i].y).abs() < 1e-5);
        }
    }

    #[test]
    fn localize_only_deduplicates_overlapping_unidentified_markers() {
        let gray = crate::render_marker_gray(0, 3, 256, 0.15).unwrap();
        let params = Params::localize_only(3).with_layers(3);
        let bank = MarkerBank::new(3).unwrap();
        let markers = detect_pipeline(&gray, &params, &bank).unwrap();
        assert_eq!(
            markers.len(),
            1,
            "expected overlapping Unidentified markers across pyramid levels to be deduplicated, got {}",
            markers.len()
        );
        assert_eq!(markers[0].status, DetectionStatus::Unidentified);
    }
}
