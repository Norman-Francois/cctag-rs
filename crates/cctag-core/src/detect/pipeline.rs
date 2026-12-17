//! Orchestration des étapes S1–S7.

use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::imaging::{canny, EdgePointCollection, Pyramid};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

use super::assemble::assemble;
use super::flow::build_candidates;
use super::vote::vote;
use crate::identify::identify_candidate;

/// Exécute le pipeline complet.
pub fn detect_pipeline(
    image: &GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    let pyramid = Pyramid::build(image, params)?;
    let processed = pyramid.processed_levels(params).len();
    let mut markers = Vec::new();

    // Du niveau le plus grossier au plus fin.
    for level_index in (0..processed).rev() {
        let level = pyramid.level(level_index);
        if level.image.width() < 3 || level.image.height() < 3 {
            continue;
        }
        let map = canny(&level.image, params)?;
        let mut collection = EdgePointCollection::from_edge_map(&map, params.max_edges);
        let vote_result = vote(&mut collection, &map, params);
        if vote_result.seeds.is_empty() {
            continue;
        }
        let mut candidates = match build_candidates(&mut collection, &vote_result, params) {
            Ok(candidates) => candidates,
            Err(_) => continue,
        };
        assemble(&mut candidates, &collection, params);

        for candidate in candidates {
            let mut marker = match identify_candidate(&candidate, &collection, bank, params) {
                Ok(marker) => marker,
                Err(_) => continue,
            };
            marker.pyramid_level = level.level;
            marker.scale = level.scale;

            // Rétro-projection en résolution d'origine (S6). Le ré-ajustement
            // fin est simplifié : on applique l'homothétie aux ellipses.
            let scale = level.scale;
            marker.center = marker.center * scale;
            for ellipse in &mut marker.ellipses {
                *ellipse = crate::geom::Ellipse::new(
                    marker.center,
                    ellipse.a * scale,
                    ellipse.b * scale,
                    ellipse.angle,
                )?;
            }
            if !params.do_identification {
                marker.id = None;
                marker.status = DetectionStatus::Unidentified;
            }
            markers.push(marker);
        }
    }

    // Déduplication déterministe : même ID et centres proches.
    markers.sort_by(|a, b| {
        a.id.cmp(&b.id)
            .then(a.center.x.total_cmp(&b.center.x))
            .then(a.center.y.total_cmp(&b.center.y))
    });
    markers.dedup_by(|a, b| a.id == b.id && a.center.distance_squared(b.center) <= 4.0);

    if markers.iter().any(|m| m.ellipses.is_empty()) {
        return Err(CctagError::Identification("ellipse manquante".into()));
    }
    Ok(markers)
}
