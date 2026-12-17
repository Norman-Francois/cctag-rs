//! S5 — Assemblage de deux segments complémentaires.

use crate::geom::Point2;
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::fit_ellipse;
use super::flow::Candidate;

/// Tente d'assembler un second segment au candidat `i`.
/// L'ordre de recherche est déterministe (index croissant).
pub fn assemble(candidates: &mut [Candidate], collection: &EdgePointCollection, params: &Params) {
    if !params.search_for_another_segment {
        return;
    }
    for i in 0..candidates.len() {
        let quality = candidates[i].quality;
        if quality < Params::ASSEMBLY_QUALITY_MIN || quality > Params::ASSEMBLY_QUALITY_MAX {
            continue;
        }
        let seed = collection.get(candidates[i].seed);
        let seed_position = Point2::new(seed.x, seed.y);
        let length = seed.flow_length;
        if length <= 0.0 {
            continue;
        }
        let radius = length * Params::ASSEMBLY_SEARCH_RADIUS_FACTOR;

        let mut found = None;
        for (j, other) in candidates.iter().enumerate() {
            if i == j || candidates[i].label == other.label {
                continue;
            }
            let other_seed = collection.get(other.seed);
            let ratio = other_seed.flow_length / length;
            if ratio < Params::ASSEMBLY_FLOW_LENGTH_MIN_RATIO
                || ratio > Params::ASSEMBLY_FLOW_LENGTH_MAX_RATIO
            {
                continue;
            }
            let d = Point2::new(other_seed.x, other_seed.y).distance_squared(seed_position);
            if d <= radius * radius {
                found = Some(j);
                break;
            }
        }
        if let Some(j) = found {
            let mut merged = candidates[i].filtered.clone();
            merged.extend_from_slice(&candidates[j].filtered);
            merged.sort_unstable();
            merged.dedup();
            if merged.len() >= 5 {
                if let Ok(ellipse) = fit_ellipse(collection, &merged) {
                    let perimeter = ellipse.perimeter();
                    if perimeter > 0.0 {
                        candidates[i].filtered = merged;
                        candidates[i].ellipse = ellipse;
                        candidates[i].quality = super::flow::angular_coverage(
                            collection,
                            &candidates[i].filtered,
                            ellipse.center,
                        );
                    }
                }
            }
        }
    }
}
