//! S5 — Assemblage de deux segments complémentaires et validation finale par niveau.
//!
//! Port fidèle de `Detection.cpp::flowComponentAssembling`,
//! `Detection.cpp::cctagDetectionFromEdgesLoopTwoIteration` et `Vote.cpp::isAnotherSegment`.

use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{fit_ellipse, median_ref, Pcg32};
use super::flow::{add_candidate_flow_to_cctag, hull, is_in_hull, Candidate};
use super::vote::VoteResult;

/// Marqueur localisé au niveau de pyramide avant rétro-projection (S6).
#[derive(Clone, Debug)]
pub struct LevelMarker {
    /// Centre de l'ellipse externe avant décalage `+0.5` (utilisé comme `centerImg` initial).
    pub center_img: Point2,
    /// Ellipse externe au niveau courant avec `+0.5` sur le centre (`CCTag.hpp:89`).
    pub outer_ellipse: Ellipse,
    /// Ellipse externe mise à l'échelle par `scale = 2^level`.
    pub rescaled_outer_ellipse: Ellipse,
    /// Anneaux `2N` au niveau de détection (`outer_points` = dernier anneau).
    pub rings: Vec<Vec<EdgeId>>,
    /// Qualité préliminaire (`scale * sum(normGradient)`).
    pub quality2: f32,
    pub pyramid_level: usize,
    pub scale: f32,
}

fn median_polar_ref(collection: &EdgePointCollection, ids: &[u32], ellipse: &Ellipse) -> f32 {
    let mut distances: Vec<f32> = ids
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            ellipse.polar_distance(Point2::new(p.x, p.y))
        })
        .collect();
    median_ref(&mut distances)
}

/// Port exact de `Vote.cpp::isAnotherSegment`.
#[allow(clippy::too_many_arguments)]
fn is_another_segment(
    rng: &mut Pcg32,
    collection: &EdgePointCollection,
    vote: &VoteResult,
    outer_ellipse: &mut Ellipse,
    outer_points: &mut Vec<EdgeId>,
    another: &Candidate,
    rings: &mut Vec<Vec<EdgeId>>,
    params: &Params,
) -> bool {
    let other_pts = &another.outer_points;
    if outer_points.len() < 5 || other_pts.len() < 5 {
        return false;
    }
    let s_ref = median_polar_ref(collection, outer_points, outer_ellipse);
    if !s_ref.is_finite() {
        return false;
    }

    let mut best_sm = f32::MAX;
    let mut cnt = 0usize;
    while cnt < 100 {
        let mut subset = Vec::with_capacity(8);
        let perm1 = rng.rand_5_k(outer_points.len());
        for &idx in &perm1[..4] {
            subset.push(outer_points[idx]);
        }
        let perm2 = rng.rand_5_k(other_pts.len());
        for &idx in &perm2[..4] {
            subset.push(other_pts[idx]);
        }
        if let Ok(ellipse) = fit_ellipse(collection, &subset) {
            let ratio = ellipse.a / ellipse.b;
            if !(0.12..=8.0).contains(&ratio) {
                cnt += 1;
                continue;
            }
            let s1 = median_polar_ref(collection, outer_points, &ellipse);
            let s2 = median_polar_ref(collection, other_pts, &ellipse);
            let s = s1 + s2;
            if s < best_sm {
                cnt = 0;
                best_sm = s;
                continue;
            }
        }
        cnt += 1;
    }

    if !best_sm.is_finite() || best_sm >= 6.0 * s_ref {
        return false;
    }

    let mut merged = outer_points.clone();
    merged.extend_from_slice(other_pts);
    let temp_ellipse = match fit_ellipse(collection, &merged) {
        Ok(e) => e,
        Err(_) => return false,
    };
    let perimeter = temp_ellipse.rasterize_perimeter();
    if perimeter <= 0.0 {
        return false;
    }
    let quality = merged.len() as f32 / perimeter;
    if quality >= 1.1 {
        return false;
    }
    let sm_final = median_polar_ref(collection, &merged, &temp_ellipse);
    if sm_final >= params.thr_median_distance_ellipse {
        return false;
    }
    if !add_candidate_flow_to_cctag(
        collection,
        vote,
        &another.filtered,
        other_pts,
        &temp_ellipse,
        rings,
        params.n_circles(),
    ) {
        return false;
    }

    *outer_points = merged;
    *outer_ellipse = temp_ellipse;
    true
}

/// Port exact de `Detection.cpp::flowComponentAssembling` +
/// `cctagDetectionFromEdgesLoopTwoIteration`.
pub fn finalize_level_markers_with_rng(
    candidates: &[Candidate],
    collection: &EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
    pyramid_level: usize,
    scale: f32,
    rng: &mut Pcg32,
) -> Vec<LevelMarker> {
    let mut out = Vec::new();
    let num_circles = params.n_circles();

    for (i, candidate) in candidates.iter().enumerate() {
        let mut outer_points = candidate.outer_points.clone();
        let mut outer_ellipse = candidate.ellipse;
        let mut rings: Vec<Vec<EdgeId>> = Vec::new();
        let perimeter = outer_ellipse.rasterize_perimeter();
        if perimeter <= 0.0 {
            continue;
        }
        let mut quality = outer_points.len() as f32 / perimeter;

        if params.search_for_another_segment
            && quality > Params::ASSEMBLY_QUALITY_MIN
            && quality < Params::ASSEMBLY_QUALITY_MAX
        {
            let seed = collection.get(candidate.seed);
            let seed_pos = Point2::new(seed.x, seed.y);
            let radius = seed.flow_length * Params::ASSEMBLY_SEARCH_RADIUS_FACTOR;
            if let Ok(area) = Ellipse::circle(seed_pos, radius.max(0.001)) {
                let mut best_score = -1isize;
                let mut best_idx = None;
                for (j, other) in candidates.iter().enumerate() {
                    if i == j || candidate.label == other.label {
                        continue;
                    }
                    let other_seed = collection.get(other.seed);
                    let fl_ratio = other_seed.flow_length / seed.flow_length;
                    if fl_ratio > Params::ASSEMBLY_FLOW_LENGTH_MIN_RATIO
                        && fl_ratio < Params::ASSEMBLY_FLOW_LENGTH_MAX_RATIO
                        && area.is_in_ellipse(Point2::new(other_seed.x, other_seed.y))
                        && (other.score as isize) > best_score
                    {
                        best_score = other.score as isize;
                        best_idx = Some(j);
                    }
                }
                if let Some(j) = best_idx {
                    if is_another_segment(
                        rng,
                        collection,
                        vote,
                        &mut outer_ellipse,
                        &mut outer_points,
                        &candidates[j],
                        &mut rings,
                        params,
                    ) {
                        let p = outer_ellipse.rasterize_perimeter();
                        if p > 0.0 {
                            quality = outer_points.len() as f32 / p;
                        }
                    }
                }
            }
        }

        if !add_candidate_flow_to_cctag(
            collection,
            vote,
            &candidate.filtered,
            &candidate.outer_points,
            &outer_ellipse,
            &mut rings,
            num_circles,
        ) {
            continue;
        }

        let rescale_ellipse = match Ellipse::new(
            outer_ellipse.center,
            outer_ellipse.a * scale,
            outer_ellipse.b * scale,
            outer_ellipse.angle,
        ) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let real_perimeter = rescale_ellipse.rasterize_perimeter();
        let real_size = quality * real_perimeter;
        if Params::rejects_for_insufficient_outer_points(quality, real_size) {
            continue;
        }

        let ratio = outer_ellipse.a / outer_ellipse.b;
        if ratio > Params::AXIS_RATIO_STRICT_MAX || ratio < Params::AXIS_RATIO_STRICT_MIN {
            continue;
        }

        let (q_in, q_out) = hull(&outer_ellipse, Params::RETRO_HULL_WIDTH);
        if outer_points.iter().any(|&id| {
            let p = collection.get(id);
            !is_in_hull(&q_in, &q_out, Point2::new(p.x, p.y))
        }) {
            continue;
        }

        let quality2: f32 = outer_points
            .iter()
            .map(|&id| collection.get(id).magnitude)
            .sum::<f32>()
            * scale;

        let center_img = outer_ellipse.center;
        // ADR-0035 : le +0.5 historique de CCTag.hpp:89 ne sert qu'au recalage
        // de recherche S6 pour les niveaux > 0 (où S6 ré-ajuste ensuite sans +0.5).
        // À L=0, garder l'origine cohérente avec canny/bilinear élimine le biais (+0.2 px)
        // et le saut entre niveaux.
        let shift = if pyramid_level > 0 { 0.5 } else { 0.0 };
        let shifted_outer = match Ellipse::new(
            Point2::new(
                outer_ellipse.center.x + shift,
                outer_ellipse.center.y + shift,
            ),
            outer_ellipse.a,
            outer_ellipse.b,
            outer_ellipse.angle,
        ) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let rescaled_outer = match Ellipse::new(
            Point2::new(
                shifted_outer.center.x * scale,
                shifted_outer.center.y * scale,
            ),
            shifted_outer.a * scale,
            shifted_outer.b * scale,
            shifted_outer.angle,
        ) {
            Ok(e) => e,
            Err(_) => continue,
        };

        out.push(LevelMarker {
            center_img,
            outer_ellipse: shifted_outer,
            rescaled_outer_ellipse: rescaled_outer,
            rings,
            quality2,
            pyramid_level,
            scale,
        });
    }

    out
}

/// Assemble les candidats compatibles in-place (utilisé pour l'inspection étape par étape).
#[deprecated(
    note = "no-op conservé pour compatibilité; utiliser finalize_level_markers_with_rng"
)]
pub fn assemble(
    candidates: &mut [Candidate],
    collection: &EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
) {
    let mut rng = Pcg32::new(params.seed);
    let markers =
        finalize_level_markers_with_rng(candidates, collection, vote, params, 0, 1.0, &mut rng);
    let _ = markers;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(deprecated)]
    fn deprecated_assemble_noop_compiles_and_runs() {
        let collection = EdgePointCollection::from_points(8, 8, Vec::new());
        let vote = VoteResult {
            seeds: Vec::new(),
            voters: Vec::new(),
            before: Vec::new(),
            after: Vec::new(),
        };
        let mut candidates = Vec::new();
        assemble(&mut candidates, &collection, &vote, &Params::default());
        assert!(candidates.is_empty());
    }
}
