//! Orchestration des étapes S1–S7.

use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::imaging::{canny, EdgePointCollection, Pyramid};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

use super::assemble::assemble;
use super::flow::build_candidates;
use super::vote::vote;
use crate::geom::Ellipse;
use crate::identify::identify_candidate;

/// Test `isEqual` de CCTag : deux marqueurs se recouvrent si le centre de
/// l'un tombe dans une petite ellipse centrée sur l'autre (ADR-0020).
fn markers_overlap(a: &DetectedMarker, b: &DetectedMarker) -> bool {
    let outer_a = match a.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let outer_b = match b.ellipses.last() {
        Some(ellipse) => ellipse,
        None => return false,
    };
    let center_a = match Ellipse::new(
        outer_a.center,
        outer_a.b * 0.5,
        outer_a.b * 0.5,
        outer_a.angle,
    ) {
        Ok(ellipse) => ellipse,
        Err(_) => return false,
    };
    let center_b = match Ellipse::new(
        outer_b.center,
        outer_b.b * 0.5,
        outer_b.b * 0.5,
        outer_b.angle,
    ) {
        Ok(ellipse) => ellipse,
        Err(_) => return false,
    };
    center_a.contains(outer_b.center) || center_b.contains(outer_a.center)
}

/// Exécute le pipeline complet.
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
            let mut marker =
                match identify_candidate(&candidate, &collection, image, bank, params, level.scale)
                {
                    Ok(marker) => marker,
                    Err(_) => continue,
                };
            marker.pyramid_level = level.level;
            marker.scale = 1.0;
            // Contrôles de plausibilité : sur une image texturée, le SVD peut
            // produire des coniques dégénérées (centres à 1e6, axes infinis).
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
            // L'heuristique historique ( tobacco reject par qualité/points) est
            // conservée dans Params mais non appliquée ici : notre estime du
            // périmètre externe est trop conservative pour des arcs partiels
            // (ADR-0013). On garde seulement des contrôles de taille minimaux.
            let size_ok = outer_perimeter >= 40.0
                && marker
                    .ellipses
                    .last()
                    .map(|e| e.a >= 5.0 && e.b >= 5.0)
                    .unwrap_or(false);
            if !center_ok || !axes_ok || marker.quality < 0.15 || !size_ok {
                continue;
            }

            if !params.do_identification {
                marker.id = None;
                marker.status = DetectionStatus::Unidentified;
            }
            markers.push(marker);
        }
    }

    // Déduplication déterministe (ADR-0020) : on garde le meilleur marqueur
    // parmi ceux dont les ellipses centrales se recouvrent.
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
