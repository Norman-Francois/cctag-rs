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
fn update_markers(dst: &mut Vec<DetectedMarker>, marker_to_add: DetectedMarker) {
    let mut flag = false;
    for current in dst.iter_mut() {
        if current.status == DetectionStatus::Reliable
            && marker_to_add.status == DetectionStatus::Reliable
            && markers_equal(current, &marker_to_add)
        {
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

    let mut prelim = Vec::with_capacity(markers.len());
    for marker in markers {
        update_markers(&mut prelim, marker);
    }
    let mut final_markers = Vec::with_capacity(prelim.len());
    for marker in prelim {
        update_markers(&mut final_markers, marker);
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
            update_markers(&mut prelim, m);
        }
        assert_eq!(prelim.len(), 2);
        assert!((prelim[0].quality - 1.2).abs() < 1e-6);
        assert!((prelim[0].center.x - 101.0).abs() < 1e-6);
    }
}
