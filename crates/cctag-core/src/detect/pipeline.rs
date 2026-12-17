//! Orchestration des étapes S1–S7.

use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::{canny, EdgePointCollection, Pyramid};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

use super::assemble::assemble;
use super::flow::{build_candidates, Candidate};
use super::reproject::{refine_outer_ellipse, select_edge_points_in_hull};
use super::vote::vote;
use crate::identify::{identify_prepared, PreparedMarker};

fn markers_overlap(a: &DetectedMarker, b: &DetectedMarker) -> bool {
    let outer_a = match a.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let outer_b = match b.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let center_a = Ellipse::new(
        outer_a.center,
        outer_a.b * 0.5,
        outer_a.b * 0.5,
        outer_a.angle,
    )
    .unwrap_or(*outer_a);
    let center_b = Ellipse::new(
        outer_b.center,
        outer_b.b * 0.5,
        outer_b.b * 0.5,
        outer_b.angle,
    )
    .unwrap_or(*outer_b);
    center_a.contains(outer_b.center) || center_b.contains(outer_a.center)
}

fn prepare_marker(
    candidate: &Candidate,
    collection: &EdgePointCollection,
    level0: &EdgePointCollection,
    params: &Params,
    scale: f32,
    level: usize,
) -> Option<PreparedMarker> {
    let mut ellipse = Ellipse::new(
        candidate.ellipse.center * scale,
        candidate.ellipse.a * scale,
        candidate.ellipse.b * scale,
        candidate.ellipse.angle,
    )
    .ok()?;

    let mut ids = candidate.rings.last().cloned().unwrap_or_else(|| {
        let mut all = candidate.filtered.clone();
        all.extend_from_slice(&candidate.segment);
        all.extend_from_slice(&candidate.children);
        all.sort_unstable();
        all.dedup();
        all
    });

    if level > 0 {
        if let Some(refined) = refine_outer_ellipse(level0, &ellipse, scale, params) {
            ellipse = refined;
        }
        ids = select_edge_points_in_hull(level0, &ellipse, scale);
        if ids.len() < 5 {
            return None;
        }
    }

    let point_collection = if level > 0 { level0 } else { collection };
    let outer_points: Vec<Point2> = ids
        .iter()
        .map(|&id: &EdgeId| {
            let p = point_collection.get(id);
            Point2::new(p.x, p.y)
        })
        .collect();

    Some(PreparedMarker {
        ellipse,
        outer_points,
        quality: candidate.quality,
        scale: 1.0,
    })
}

pub fn detect_pipeline(
    image: &GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    let pyramid = Pyramid::build(image, params)?;
    let processed = pyramid.processed_levels(params).len();
    let image_width = image.width() as f32;
    let image_height = image.height() as f32;
    let max_dimension = image_width.max(image_height);
    let margin = max_dimension * 0.02;
    let mut markers = Vec::new();

    let mut maps = Vec::with_capacity(processed);
    let mut collections: Vec<EdgePointCollection> = Vec::with_capacity(processed);
    for level_index in 0..processed {
        let level = pyramid.level(level_index);
        if level.image.width() < 3 || level.image.height() < 3 {
            maps.push(None);
            collections.push(EdgePointCollection::from_points(
                level.image.width(),
                level.image.height(),
                Vec::new(),
            ));
            continue;
        }
        let map = canny(&level.image, params)?;
        maps.push(Some(map.clone()));
        collections.push(EdgePointCollection::from_edge_map(&map, params.max_edges));
    }
    let level0 = collections[0].clone();

    for level_index in (0..processed).rev() {
        let level = pyramid.level(level_index);
        let collection = &mut collections[level_index];
        let map = match &maps[level_index] {
            Some(map) => map,
            None => continue,
        };
        if collection.is_empty() {
            continue;
        }
        let vote_result = vote(collection, map, params);
        if vote_result.seeds.is_empty() {
            continue;
        }
        let mut candidates = match build_candidates(collection, &vote_result, params, level.scale) {
            Ok(candidates) => candidates,
            Err(_) => continue,
        };
        assemble(&mut candidates, collection, &vote_result, params);

        for candidate in candidates {
            let prepared = match prepare_marker(
                &candidate,
                collection,
                &level0,
                params,
                level.scale,
                level.level,
            ) {
                Some(prepared) => prepared,
                None => continue,
            };
            let mut marker = match identify_prepared(&prepared, image, bank, params) {
                Ok(marker) => marker,
                Err(_) => continue,
            };
            marker.pyramid_level = level.level;
            marker.scale = 1.0;

            let center_ok = marker.center.x.is_finite()
                && marker.center.y.is_finite()
                && marker.center.x >= -margin
                && marker.center.x <= image_width + margin
                && marker.center.y >= -margin
                && marker.center.y <= image_height + margin;
            let axes_ok = marker.ellipses.iter().all(|ellipse| {
                ellipse.a.is_finite()
                    && ellipse.b.is_finite()
                    && ellipse.a > 0.1
                    && ellipse.b > 0.1
                    && ellipse.a <= max_dimension * 0.5
                    && ellipse.b <= max_dimension * 0.5
            });
            let outer_perimeter = marker
                .ellipses
                .last()
                .map(|ellipse| ellipse.perimeter())
                .unwrap_or(0.0);
            let size_ok = outer_perimeter >= 40.0
                && marker
                    .ellipses
                    .last()
                    .map(|e| e.a >= 5.0 && e.b >= 5.0)
                    .unwrap_or(false);
            if !center_ok || !axes_ok || !size_ok {
                continue;
            }

            if !params.do_identification {
                marker.id = None;
                marker.status = DetectionStatus::Unidentified;
            }
            markers.push(marker);
        }
    }

    markers.sort_by(|a, b| {
        b.quality
            .total_cmp(&a.quality)
            .then(a.id.cmp(&b.id))
            .then(a.center.x.total_cmp(&b.center.x))
            .then(a.center.y.total_cmp(&b.center.y))
    });
    markers.dedup_by(|a, b| markers_overlap(a, b));

    if markers.iter().any(|m| m.ellipses.is_empty()) {
        return Err(CctagError::Identification("ellipse manquante".into()));
    }
    Ok(markers)
}
