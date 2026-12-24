//! S4 — Flow components : liage convexe, enfants, robustesse, ellipse externe.
//!
//! Port fidèle de `Vote.cpp::edgeLinking*`, `Vote.cpp::childrenOf`,
//! `EllipseGrowing.cpp` et `Detection.cpp`.

use std::collections::{HashSet, VecDeque};
use std::f32::consts::{FRAC_PI_4, TAU};

use crate::error::{CctagError, Result};
use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{
    fit_circle, fit_ellipse, is_good_eg_points, median_ref, robust_outlier_removal_with_rng, Pcg32,
};
use super::vote::VoteResult;

/// Un composant de flux, candidat à être un marqueur.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// Edge-point identifier of the seed that initiated this candidate.
    pub seed: EdgeId,
    /// Arc elliptique interne (segment convexe).
    pub segment: Vec<EdgeId>,
    /// Points votants (ellipse externe).
    pub children: Vec<EdgeId>,
    /// Points retenus après élimination d'outliers.
    pub filtered: Vec<EdgeId>,
    /// Points de l'ellipse externe après `ellipseGrowing2`.
    pub outer_points: Vec<EdgeId>,
    /// Ellipse externe estimée.
    pub ellipse: Ellipse,
    /// Nombre de points enfants : score du candidat.
    pub score: usize,
    /// Étiquette de segment partagé.
    pub label: Option<usize>,
    /// Fraction du périmètre rastérisé couverte.
    pub quality: f32,
    /// Points des `2N` anneaux concentriques, du plus interne au plus externe.
    pub rings: Vec<Vec<EdgeId>>,
}

#[inline]
fn position(collection: &EdgePointCollection, id: EdgeId) -> Point2 {
    let p = collection.get(id);
    Point2::new(p.x, p.y)
}

/// Liage convexe dans une direction (`Vote.cpp::edgeLinkingDir`).
#[allow(clippy::too_many_arguments)]
fn link_direction(
    collection: &EdgePointCollection,
    processed_in: &mut [bool],
    local_processed: &mut HashSet<(i32, i32)>,
    seed: EdgeId,
    dir: i32,
    window: usize,
    average_vote_min: f32,
    voter_counts: &[usize],
    segment: &mut VecDeque<EdgeId>,
) {
    const XOFF: [i32; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
    const YOFF: [i32; 8] = [0, -1, -1, -1, 0, 1, 1, 1];
    const MAX_LENGTH: usize = 100;

    let mut current = seed;
    let mut phi: VecDeque<f32> = VecDeque::with_capacity(window + 1);
    let mut average_vote = voter_counts[current as usize] as f32;
    let mut branch_len = 1usize;
    let mut found = true;
    let mut iterations = 0usize;
    let mut stop = 0i32;

    while iterations < MAX_LENGTH && found && average_vote >= average_vote_min {
        let p = *collection.get(current);
        let angle = (p.gy.atan2(p.gx) + TAU).rem_euclid(TAU);
        phi.push_back(angle);
        if phi.len() > window {
            phi.pop_front();
        }
        let shifting = (((angle + FRAC_PI_4) / TAU) * 8.0).round() as i32 - 1;

        let mut j = 0i32;
        stop = 0;
        while stop == 0 {
            if j >= 8 {
                stop = -1; // EDGE_NOT_FOUND
            } else {
                let k = if dir == 1 {
                    (8 - shifting + j).rem_euclid(8) as usize
                } else {
                    (shifting + j).rem_euclid(8) as usize
                };
                let sx = p.x as i32 + XOFF[k];
                let sy = p.y as i32 + dir * YOFF[k];
                if sx >= 0
                    && sx < collection.width as i32
                    && sy >= 0
                    && sy < collection.height as i32
                {
                    if let Some(nid) = collection.at(sx as u32, sy as u32) {
                        if !local_processed.contains(&(sx, sy)) {
                            let delta = phi.back().copied().unwrap_or(0.0)
                                - phi.front().copied().unwrap_or(0.0);
                            if phi.len() == window {
                                if dir as f32 * delta.sin() < 0.0 {
                                    stop = -2; // CONVEXITY_LOST
                                }
                            } else {
                                let s = dir as f32 * delta.sin();
                                let c = delta.cos();
                                if (s < -0.707 && c > 0.0) || (s < 0.0 && c < 0.0) {
                                    stop = -2;
                                }
                            }
                            if stop == 0 {
                                let cur_p = collection.get(current);
                                local_processed.insert((cur_p.x as i32, cur_p.y as i32));
                                current = nid;
                                if dir > 0 {
                                    segment.push_back(current);
                                } else {
                                    segment.push_front(current);
                                }
                                average_vote = (average_vote * branch_len as f32
                                    + voter_counts[current as usize] as f32)
                                    / (branch_len as f32 + 1.0);
                                branch_len += 1;
                                stop = 1;
                            }
                            let cur_p = collection.get(current);
                            local_processed.insert((cur_p.x as i32, cur_p.y as i32));
                        }
                    }
                }
            }
            j += 1;
        }
        found = stop == 1;
        iterations += 1;
    }

    if iterations == MAX_LENGTH || stop == -2 {
        if segment.len() > window {
            if dir > 0 {
                for &id in segment.iter().take(segment.len() - window) {
                    processed_in[id as usize] = true;
                }
            } else {
                for &id in segment.iter().skip(window) {
                    processed_in[id as usize] = true;
                }
            }
        }
    } else if stop == -1 {
        for &id in segment.iter() {
            processed_in[id as usize] = true;
        }
    }
}

/// Construit le segment convexe passant par un seed (`Vote.cpp::edgeLinking`).
fn edge_linking(
    collection: &EdgePointCollection,
    processed_in: &mut [bool],
    seed: EdgeId,
    params: &Params,
    voter_counts: &[usize],
) -> Vec<EdgeId> {
    let mut local_processed = HashSet::new();
    let mut segment = VecDeque::new();
    segment.push_back(seed);
    processed_in[seed as usize] = true;
    let sp = collection.get(seed);
    local_processed.insert((sp.x as i32, sp.y as i32));

    link_direction(
        collection,
        processed_in,
        &mut local_processed,
        seed,
        1,
        params.window_size_on_inner_elliptic_segment,
        params.average_vote_min,
        voter_counts,
        &mut segment,
    );
    link_direction(
        collection,
        processed_in,
        &mut local_processed,
        seed,
        -1,
        params.window_size_on_inner_elliptic_segment,
        params.average_vote_min,
        voter_counts,
        &mut segment,
    );
    segment.into_iter().collect()
}

/// Récupère les points votants des points du segment dans l'ordre du C++ (`Vote.cpp::childrenOf`).
fn children_of(segment: &[EdgeId], vote: &VoteResult) -> Vec<EdgeId> {
    let vote_max = segment
        .iter()
        .map(|&id| vote.voters[id as usize].len())
        .max()
        .unwrap_or(1)
        .max(1);
    let threshold = vote_max / 14;
    let mut children = Vec::new();
    for &id in segment {
        let voters = &vote.voters[id as usize];
        if !voters.is_empty() && voters.len() >= threshold {
            children.extend_from_slice(voters);
        }
    }
    children
}

pub(crate) fn hull(ellipse: &Ellipse, delta: f32) -> (Ellipse, Ellipse) {
    let inner = Ellipse::new(
        ellipse.center,
        (ellipse.a - delta).max(0.001),
        (ellipse.b - delta).max(0.001),
        ellipse.angle,
    )
    .unwrap_or(*ellipse);
    let outer = Ellipse::new(
        ellipse.center,
        ellipse.a + delta,
        ellipse.b + delta,
        ellipse.angle,
    )
    .unwrap_or(*ellipse);
    (inner, outer)
}

/// `isInHull` du C++ : le point doit être entre les deux coniques.
#[inline]
pub(crate) fn is_in_hull(inner: &Ellipse, outer: &Ellipse, point: Point2) -> bool {
    inner.conic_value(point) * outer.conic_value(point) < 0.0
}

/// Parcours récursif/DFS des points connectés dans le hull (`EllipseGrowing.cpp::connectedPoint`).
fn connected_points(
    collection: &EdgePointCollection,
    processed: &mut [u64],
    mask: u64,
    inner: &Ellipse,
    outer: &Ellipse,
    start: EdgeId,
    output: &mut Vec<EdgeId>,
) {
    let start_point = collection.get(start);
    let mut stack = vec![(start_point.x as i32, start_point.y as i32)];
    processed[start as usize] |= mask;
    const XOFF: [i32; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
    const YOFF: [i32; 8] = [0, -1, -1, -1, 0, 1, 1, 1];

    while let Some((x, y)) = stack.pop() {
        for k in 0..8 {
            let sx = x + XOFF[k];
            let sy = y + YOFF[k];
            if sx < 0 || sy < 0 || sx >= collection.width as i32 || sy >= collection.height as i32 {
                continue;
            }
            let id = match collection.at(sx as u32, sy as u32) {
                Some(id) => id,
                None => continue,
            };
            if processed[id as usize] & mask != 0 {
                continue;
            }
            let p = collection.get(id);
            let point = Point2::new(p.x, p.y);
            if !is_in_hull(inner, outer, point) {
                continue;
            }
            let to_center = inner.center - point;
            if p.gx * to_center.x + p.gy * to_center.y >= 0.0 {
                continue;
            }
            processed[id as usize] |= mask;
            output.push(id);
            stack.push((sx, sy));
        }
    }
}

fn grow_hull(
    collection: &EdgePointCollection,
    points: &mut Vec<EdgeId>,
    ellipse: &Ellipse,
    width: f32,
    mask: u64,
    processed: &mut [u64],
) {
    let (inner, outer) = hull(ellipse, width);
    let initial_len = points.len();
    for index in 0..initial_len {
        let id = points[index];
        connected_points(collection, processed, mask, &inner, &outer, id, points);
    }
}

/// Port exact de `ellipseGrowingInit` + `ellipseGrowing2` (`EllipseGrowing.cpp:301-509`).
fn ellipse_growing(
    collection: &EdgePointCollection,
    filtered: &[EdgeId],
    params: &Params,
    run_id: usize,
) -> Result<(Vec<EdgeId>, Ellipse)> {
    let mask = 1u64 << (run_id % 64);
    let good_init = is_good_eg_points(collection, filtered);
    let mut ellipse = if good_init {
        fit_ellipse(collection, filtered)?
    } else {
        fit_circle(collection, filtered)?
    };
    let mut processed = vec![0u64; collection.len()];
    let mut points = filtered.to_vec();
    for &id in &points {
        processed[id as usize] |= mask;
    }

    if !good_init {
        let mut last_size = 0isize;
        let mut new_size = points.len() as isize;
        let mut max_points = new_size;
        let mut best_iteration = 0usize;
        let mut sets: Vec<Vec<EdgeId>> = vec![points.clone()];
        let mut iteration = 1usize;

        while new_size - last_size > 0 {
            let (inner, outer) = hull(&ellipse, params.ellipse_growing_elliptic_hull_width);
            last_size = points
                .iter()
                .filter(|&&id| {
                    let p = collection.get(id);
                    is_in_hull(&inner, &outer, Point2::new(p.x, p.y))
                })
                .count() as isize;

            grow_hull(
                collection,
                &mut points,
                &ellipse,
                params.ellipse_growing_elliptic_hull_width,
                mask,
                &mut processed,
            );
            sets.push(points.clone());

            ellipse = fit_circle(collection, &points)?;
            let (new_inner, new_outer) = hull(&ellipse, params.ellipse_growing_elliptic_hull_width);
            new_size = points
                .iter()
                .filter(|&&id| {
                    let p = collection.get(id);
                    is_in_hull(&new_inner, &new_outer, Point2::new(p.x, p.y))
                })
                .count() as isize;
            if new_size > max_points {
                max_points = new_size;
                best_iteration = iteration;
            }
            iteration += 1;
        }
        points = sets[best_iteration].clone();
        for set in &sets {
            for &id in set {
                processed[id as usize] &= !mask;
            }
        }
        for &id in &points {
            processed[id as usize] |= mask;
        }
    }

    let mut previous_len = 0usize;
    let mut ellipse = fit_ellipse(collection, &points)?;
    while points.len() > previous_len {
        previous_len = points.len();
        grow_hull(
            collection,
            &mut points,
            &ellipse,
            params.ellipse_growing_elliptic_hull_width,
            mask,
            &mut processed,
        );
        ellipse = fit_ellipse(collection, &points)?;
    }
    Ok((points, ellipse))
}

/// Port exact de `addCandidateFlowtoCCTag` (`EllipseGrowing.cpp:79-202`).
pub(crate) fn add_candidate_flow_to_cctag(
    collection: &EdgePointCollection,
    vote: &VoteResult,
    filtered: &[EdgeId],
    outer_points: &[EdgeId],
    outer_ellipse: &Ellipse,
    rings: &mut Vec<Vec<EdgeId>>,
    num_circles: usize,
) -> bool {
    if rings.len() != num_circles {
        rings.resize_with(num_circles, Vec::new);
    }
    rings[num_circles - 1].extend_from_slice(outer_points);

    let mut processed_aux = vec![false; collection.len()];
    let mut n_grad_out = 0usize;
    let mut n_added = 0usize;

    for &pid in filtered {
        let outer = *collection.get(pid);
        let la = outer.x - outer_ellipse.center.x;
        let lb = outer.y - outer_ellipse.center.y;
        let lc = -la * outer_ellipse.center.x - lb * outer_ellipse.center.y;
        let s1 = la * outer.x + lb * outer.y + lc;

        let mut current = pid;
        let mut dir = -1i32;

        for j in 1..num_circles {
            let next = if dir == -1 {
                vote.before[current as usize]
            } else {
                vote.after[current as usize]
            };
            let Some(next_id) = next else {
                rings.clear();
                return false;
            };
            current = next_id;

            if !processed_aux[current as usize] {
                processed_aux[current as usize] = true;
                let point = *collection.get(current);
                let norm_grad = point.magnitude;
                let to_center = outer_ellipse.center - Point2::new(point.x, point.y);
                let dist_center = to_center.norm();
                let s2 = la * point.x + lb * point.y + lc;

                if outer_ellipse.is_in_ellipse(Point2::new(point.x, point.y)) && (s1 * s2 > 0.0) {
                    if j >= num_circles.saturating_sub(2) && norm_grad > 0.0 && dist_center > 0.0 {
                        let dot = (point.gx * to_center.x + point.gy * to_center.y)
                            / (norm_grad * dist_center);
                        if (-dir as f32) * dot < -0.5 {
                            n_grad_out += 1;
                        }
                    }
                    rings[num_circles - j - 1].push(current);
                    if j >= num_circles.saturating_sub(2) {
                        n_added += 1;
                    }
                } else {
                    rings.clear();
                    return false;
                }
            }
            dir = -dir;
        }
    }

    if n_added > 0 && (n_grad_out as f32 / n_added as f32) > 0.5 {
        rings.clear();
        return false;
    }
    true
}

/// Construit les candidats des boucles 1 et 2 (`Detection.cpp:68-266, 596-655`).
pub fn build_candidates_with_rng(
    collection: &mut EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
    rng: &mut Pcg32,
) -> Result<Vec<Candidate>> {
    if vote.seeds.is_empty() {
        return Err(CctagError::Identification("aucun seed".into()));
    }
    let n = collection.len();
    let voter_counts: Vec<usize> = vote.voters.iter().map(Vec::len).collect();
    let mut processed_in = vec![false; n];

    let max_seeds = (collection.height as usize / 2).max(params.maximum_nb_seeds);
    let n_seeds = vote.seeds.len().min(max_seeds);

    let mut first_pass: Vec<(f32, EdgeId, Vec<EdgeId>)> = Vec::new();
    for &seed in &vote.seeds[..n_seeds] {
        if processed_in[seed as usize] {
            continue;
        }
        let segment = edge_linking(collection, &mut processed_in, seed, params, &voter_counts);
        let received: usize = segment.iter().map(|&id| voter_counts[id as usize]).sum();
        let voted = segment
            .iter()
            .filter(|&&id| voter_counts[id as usize] > 0)
            .count();
        let average = if voted > 0 {
            (received as f32) * (received as f32) / voted as f32
        } else {
            0.0
        };
        // Insertion triée décroissante (`std::lower_bound(..., c1 > c2)` de `Detection.cpp:107`).
        let pos = first_pass
            .iter()
            .position(|entry| average >= entry.0)
            .unwrap_or(first_pass.len());
        first_pass.insert(pos, (average, seed, segment));
    }
    first_pass.truncate(params.maximum_nb_candidates_loop_two);

    let mut candidates = Vec::new();
    let mut n_segment_out = vec![-1isize; n];
    let mut next_label = 0usize;

    for (run_id, (_, seed, segment)) in first_pass.into_iter().enumerate() {
        let children = children_of(&segment, vote);
        if children.len() < params.min_points_segment_candidate {
            continue;
        }
        let score = children.len();
        let (filtered, _) = robust_outlier_removal_with_rng(
            collection,
            &children,
            params.thresh_robust_estimation_of_outer_ellipse,
            true,
            Params::OUTLIER_MAX_ITERATIONS,
            rng,
        );
        if filtered.len() < 5 {
            continue;
        }

        let common = filtered
            .iter()
            .map(|&id| n_segment_out[id as usize])
            .find(|&lbl| lbl != -1);
        let label = match common {
            Some(lbl) => lbl as usize,
            None => {
                let lbl = next_label;
                next_label += 1;
                lbl
            }
        };
        for &id in &filtered {
            n_segment_out[id as usize] = label as isize;
        }

        let (outer_points, ellipse) = match ellipse_growing(collection, &filtered, params, run_id) {
            Ok(result) => result,
            Err(_) => continue,
        };

        let mut distances: Vec<f32> = outer_points
            .iter()
            .map(|&id| ellipse.polar_distance(position(collection, id)))
            .collect();
        let sm_final = median_ref(&mut distances);
        if sm_final > params.thr_median_distance_ellipse {
            continue;
        }
        let perimeter = ellipse.rasterize_perimeter();
        if perimeter <= 0.0 {
            continue;
        }
        let quality = outer_points.len() as f32 / perimeter;
        if quality > 1.1 {
            continue;
        }
        let ratio = ellipse.a / ellipse.b;
        if ratio < Params::AXIS_RATIO_LOOSE_MIN || ratio > Params::AXIS_RATIO_LOOSE_MAX {
            continue;
        }

        candidates.push(Candidate {
            seed,
            segment,
            children,
            filtered,
            outer_points,
            ellipse,
            score,
            label: Some(label),
            quality,
            rings: Vec::new(),
        });
    }

    if candidates.is_empty() {
        return Err(CctagError::Identification("aucun candidat valide".into()));
    }
    Ok(candidates)
}

/// Construit les candidats avec un RNG initialisé par `params.seed`.
pub fn build_candidates(
    collection: &mut EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
    _scale: f32,
) -> Result<Vec<Candidate>> {
    let mut rng = Pcg32::new(params.seed);
    build_candidates_with_rng(collection, vote, params, &mut rng)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::EdgePoint;

    #[test]
    fn link_direction_uses_branch_len_for_average_vote() {
        let collection = EdgePointCollection::from_points(
            16,
            16,
            vec![
                EdgePoint::new(2.0, 5.0, 0.0, 1.0),
                EdgePoint::new(3.0, 5.0, 0.0, 1.0),
                EdgePoint::new(4.0, 5.0, 0.0, 1.0),
            ],
        );
        let voter_counts = [10usize, 0, 0];
        let mut processed_in = vec![false; 3];
        let mut local_processed = HashSet::new();
        local_processed.insert((2, 5));
        let mut segment = VecDeque::from([0 as EdgeId]);
        // After adding point 1 (0 votes), true average is (10 + 0) / 2 = 5.0 < 6.0,
        // so linking must stop before point 2.
        link_direction(
            &collection,
            &mut processed_in,
            &mut local_processed,
            0,
            1,
            5,
            6.0,
            &voter_counts,
            &mut segment,
        );
        assert_eq!(
            segment.len(),
            2,
            "segment should stop at 2 points: {segment:?}"
        );
    }

    #[test]
    fn link_direction_negative_dir_leaves_front_window_unmarked() {
        let angles = [1.50f32, 1.45, 1.40, 1.35, 1.55, 1.55];
        let points: Vec<EdgePoint> = angles
            .iter()
            .enumerate()
            .map(|(i, &a)| EdgePoint::new((10 - i) as f32, 5.0, a.cos(), a.sin()))
            .collect();
        let collection = EdgePointCollection::from_points(16, 16, points);
        let voter_counts = vec![10usize; angles.len()];
        let mut processed_in = vec![false; angles.len()];
        processed_in[0] = true;
        let mut local_processed = HashSet::new();
        local_processed.insert((10, 5));
        let mut segment = VecDeque::from([0 as EdgeId]);

        link_direction(
            &collection,
            &mut processed_in,
            &mut local_processed,
            0,
            -1,
            2,
            1.0,
            &voter_counts,
            &mut segment,
        );
        // segment is [4, 3, 2, 1, 0]; window = 2 newest points at front (4, 3) stay unmarked.
        assert_eq!(segment.len(), 5, "unexpected segment: {segment:?}");
        assert!(
            !processed_in[segment[0] as usize],
            "newest front point must stay unmarked"
        );
        assert!(
            !processed_in[segment[1] as usize],
            "second front point must stay unmarked"
        );
        for &id in segment.iter().skip(2) {
            assert!(processed_in[id as usize], "older point {id} must be marked");
        }
    }

    #[test]
    fn build_candidates_does_not_overflow_i32_on_large_voter_count() {
        let mut collection =
            EdgePointCollection::from_points(8, 8, vec![EdgePoint::new(4.0, 4.0, 1.0, 0.0)]);
        let vote = VoteResult {
            seeds: vec![0],
            voters: vec![vec![0; 50_000]],
            before: vec![None],
            after: vec![None],
        };
        let mut rng = Pcg32::new(1);
        // Should not panic with i32 multiplication overflow (50_000^2 > i32::MAX).
        let res = build_candidates_with_rng(&mut collection, &vote, &Params::default(), &mut rng);
        assert!(res.is_err());
    }
}
