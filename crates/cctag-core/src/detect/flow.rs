//! S4 — Flow components : liage convexe, enfants, robustesse, ellipse externe.
//!
//! Les copies inutiles et les mutex globaux du C++ ne sont pas reproduits
//! (voir ADR-0005, ADR-0010 et ADR-0013).

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_4, TAU};

use crate::error::{CctagError, Result};
use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{fit_circle, fit_ellipse, is_good_eg_points, median, robust_outlier_removal};
use super::vote::VoteResult;

/// Tolérance radiale au carré (en pixels du niveau) pour `isInEllipse`.
const RING_RADIAL_TOLERANCE_SQUARED: f32 = 400.0;

/// Un composant de flux, candidat à être un marqueur.
#[derive(Clone, Debug)]
pub struct Candidate {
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
    /// Fraction du périmètre de l'ellipse couverte.
    pub quality: f32,
    /// Points des `2N` anneaux concentriques, du plus interne au plus externe.
    pub rings: Vec<Vec<EdgeId>>,
}

#[inline]
fn position(collection: &EdgePointCollection, id: EdgeId) -> Point2 {
    let p = collection.get(id);
    Point2::new(p.x, p.y)
}

/// Liage convexe dans une direction (adapté de `edgeLinkingDir`).
#[allow(clippy::too_many_arguments)]
fn link_direction(
    collection: &EdgePointCollection,
    processed: &mut [bool],
    seed: EdgeId,
    dir: i32,
    window: usize,
    average_vote_min: f32,
    voter_counts: &[usize],
    segment: &mut Vec<EdgeId>,
) {
    const XOFF: [i32; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
    const YOFF: [i32; 8] = [0, -1, -1, -1, 0, 1, 1, 1];

    let mut current = seed;
    let mut phi: VecDeque<f32> = VecDeque::with_capacity(window + 1);
    let mut average_vote = voter_counts[current as usize] as f32;
    let mut found = true;
    let mut iterations = 0usize;

    while iterations < 100 && found && average_vote >= average_vote_min {
        let p = collection.get(current);
        let angle = p.gy.atan2(p.gx).rem_euclid(TAU);
        phi.push_back(angle);
        if phi.len() > window {
            phi.pop_front();
        }
        let shifting = ((angle + FRAC_PI_4) / TAU * 8.0).round() as i32 - 1;

        let mut stop = 0i32;
        for j in 0..8i32 {
            let k = if dir == 1 {
                (8 - shifting + j).rem_euclid(8) as usize
            } else {
                (shifting + j).rem_euclid(8) as usize
            };
            let sx = p.x as i32 + XOFF[k];
            let sy = p.y as i32 + dir * YOFF[k];
            if sx < 0 || sy < 0 || sx >= collection.width as i32 || sy >= collection.height as i32 {
                continue;
            }
            let id = match collection.at(sx as u32, sy as u32) {
                Some(id) => id,
                None => continue,
            };
            if processed[id as usize] {
                continue;
            }
            let delta = phi.back().copied().unwrap_or(0.0) - phi.front().copied().unwrap_or(0.0);
            if phi.len() == window {
                if dir as f32 * delta.sin() < 0.0 {
                    stop = -2; // convexité perdue
                }
            } else {
                let s = dir as f32 * delta.sin();
                let c = delta.cos();
                if (s < -0.707 && c > 0.0) || (s < 0.0 && c < 0.0) {
                    stop = -2;
                }
            }
            if stop == 0 {
                processed[id as usize] = true;
                current = id;
                if dir > 0 {
                    segment.push(id);
                } else {
                    segment.insert(0, id);
                }
                average_vote = (average_vote * segment.len() as f32
                    + voter_counts[id as usize] as f32)
                    / (segment.len() as f32 + 1.0);
                stop = 1;
            }
        }
        found = stop == 1;
        iterations += 1;
    }
}

/// Construit le segment convexe passant par un seed.
fn edge_linking(
    collection: &EdgePointCollection,
    processed: &mut [bool],
    seed: EdgeId,
    params: &Params,
    voter_counts: &[usize],
) -> Vec<EdgeId> {
    let mut segment = vec![seed];
    processed[seed as usize] = true;
    link_direction(
        collection,
        processed,
        seed,
        1,
        params.window_size_on_inner_elliptic_segment,
        params.average_vote_min,
        voter_counts,
        &mut segment,
    );
    link_direction(
        collection,
        processed,
        seed,
        -1,
        params.window_size_on_inner_elliptic_segment,
        params.average_vote_min,
        voter_counts,
        &mut segment,
    );
    segment
}

/// Récupère les points votants des points du segment (enfants).
fn children_of(segment: &[EdgeId], vote: &VoteResult) -> Vec<EdgeId> {
    let vote_max = segment
        .iter()
        .map(|&id| vote.voters[id as usize].len())
        .max()
        .unwrap_or(0);
    let threshold = vote_max / 14;
    let mut children = Vec::new();
    for &id in segment {
        let voters = &vote.voters[id as usize];
        if voters.len() >= threshold {
            children.extend_from_slice(voters);
        }
    }
    children.sort_unstable();
    children.dedup();
    children
}

fn hull(ellipse: &Ellipse, delta: f32) -> (Ellipse, Ellipse) {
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
fn is_in_hull(inner: &Ellipse, outer: &Ellipse, point: Point2) -> bool {
    inner.conic_value(point) * outer.conic_value(point) < 0.0
}

/// Parcours en profondeur des points connectés dans le hull (ADR-0025).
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
        let p = collection.get(id);
        connected_points(collection, processed, mask, &inner, &outer, id, points);
        let _ = p;
    }
}

/// Port de `ellipseGrowingInit` + `ellipseGrowing2`.
fn ellipse_growing(
    collection: &EdgePointCollection,
    filtered: &[EdgeId],
    params: &Params,
    run_id: usize,
) -> Result<(Vec<EdgeId>, Ellipse)> {
    let mask = 1u64 << (run_id % 64);
    let good_init = is_good_eg_points(collection, filtered);
    let mut ellipse = if good_init {
        fit_ellipse(collection, filtered).or_else(|_| fit_circle(collection, filtered))?
    } else {
        fit_circle(collection, filtered)?
    };
    let mut processed = vec![0u64; collection.len()];
    let mut points = filtered.to_vec();
    for &id in &points {
        processed[id as usize] |= mask;
    }

    if !good_init {
        let mut sets: Vec<Vec<EdgeId>> = vec![points.clone()];
        let mut ellipses: Vec<Ellipse> = vec![ellipse];
        let mut max_points = points.len();
        let mut best_iteration = 0usize;
        let mut previous_count = 0usize;
        let mut iteration = 1usize;
        loop {
            let (inner, outer) = hull(&ellipse, params.ellipse_growing_elliptic_hull_width);
            let local_count = points
                .iter()
                .filter(|&&id| {
                    let p = collection.get(id);
                    is_in_hull(&inner, &outer, Point2::new(p.x, p.y))
                })
                .count();
            if local_count == previous_count {
                break;
            }
            previous_count = local_count;
            grow_hull(
                collection,
                &mut points,
                &ellipse,
                params.ellipse_growing_elliptic_hull_width,
                mask,
                &mut processed,
            );
            sets.push(points.clone());
            ellipses.push(ellipse);
            ellipse = fit_circle(collection, &points)?;
            let (new_inner, new_outer) = hull(&ellipse, params.ellipse_growing_elliptic_hull_width);
            let new_count = points
                .iter()
                .filter(|&&id| {
                    let p = collection.get(id);
                    is_in_hull(&new_inner, &new_outer, Point2::new(p.x, p.y))
                })
                .count();
            if new_count > max_points {
                max_points = new_count;
                best_iteration = iteration;
            }
            iteration += 1;
            if iteration > 6 || new_count <= previous_count {
                break;
            }
        }
        points = sets[best_iteration].clone();
        ellipse = ellipses[best_iteration];
    }

    let mut previous_len = 0usize;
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
        ellipse = fit_ellipse(collection, &points).unwrap_or(ellipse);
    }
    Ok((points, ellipse))
}

/// Construit les `2N` anneaux de points en suivant les liens `before`/`after`
/// depuis l'ellipse externe (port de `addCandidateFlowtoCCTag`).
pub(crate) fn build_rings(
    collection: &EdgePointCollection,
    vote: &VoteResult,
    candidate: &mut Candidate,
    params: &Params,
    strict: bool,
) -> bool {
    let circles = params.n_circles();
    let mut rings: Vec<Vec<EdgeId>> = vec![Vec::new(); circles];
    rings[circles - 1] = candidate.outer_points.clone();
    if rings[circles - 1].is_empty() {
        return false;
    }

    let mut processed_aux = vec![false; collection.len()];
    let mut gradient_out = 0usize;
    let mut gradient_checked = 0usize;

    for &outer_id in &candidate.outer_points {
        let outer = *collection.get(outer_id);
        let ax = outer.x - candidate.ellipse.center.x;
        let ay = outer.y - candidate.ellipse.center.y;
        let outer_side = ax * outer.x + ay * outer.y
            - ax * candidate.ellipse.center.x
            - ay * candidate.ellipse.center.y;
        if outer_side <= 0.0 {
            continue;
        }
        let mut current = outer_id;
        let mut inward = true;

        for j in 1..circles {
            current = if inward {
                match vote.before[current as usize] {
                    Some(id) => id,
                    None => {
                        if strict {
                            return false;
                        }
                        break;
                    }
                }
            } else {
                match vote.after[current as usize] {
                    Some(id) => id,
                    None => {
                        if strict {
                            return false;
                        }
                        break;
                    }
                }
            };
            // Le C++ inverse `dir` après chaque pas.
            let step_dir = if inward { -1.0f32 } else { 1.0f32 };
            inward = !inward;

            let point = *collection.get(current);
            if !processed_aux[current as usize] {
                processed_aux[current as usize] = true;
                let position = Point2::new(point.x, point.y);
                let side = ax * point.x + ay * point.y
                    - ax * candidate.ellipse.center.x
                    - ay * candidate.ellipse.center.y;
                if side * outer_side <= 0.0
                    || candidate.ellipse.polar_distance(position) > RING_RADIAL_TOLERANCE_SQUARED
                {
                    if strict {
                        return false;
                    }
                    break;
                }
                if j >= circles.saturating_sub(2) && point.magnitude > 1e-3 {
                    let to_center = candidate.ellipse.center - position;
                    let norm = to_center.norm();
                    if norm > 1e-3 {
                        let alignment = (point.gx * to_center.x + point.gy * to_center.y)
                            / (point.magnitude * norm);
                        gradient_checked += 1;
                        // Exact C++ : `-dir * dot < -0.5`.
                        if -step_dir * alignment < -0.5 {
                            gradient_out += 1;
                        }
                    }
                }
            }
            rings[circles - j - 1].push(current);
        }
    }
    if strict && gradient_checked > 0 && gradient_out * 2 > gradient_checked {
        return false;
    }
    let nonempty = rings.iter().filter(|ring| !ring.is_empty()).count();
    if strict {
        if nonempty != circles {
            return false;
        }
    } else if nonempty < 2 {
        return false;
    }
    candidate.rings = rings.into_iter().filter(|ring| !ring.is_empty()).collect();
    true
}

/// Construit les candidats à partir des seeds du vote.
pub fn build_candidates(
    collection: &mut EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
    scale: f32,
) -> Result<Vec<Candidate>> {
    let n = collection.len();
    let voter_counts: Vec<usize> = vote.voters.iter().map(Vec::len).collect();
    let mut processed = vec![false; n];

    let mut first_pass: Vec<(f32, EdgeId, Vec<EdgeId>)> = Vec::new();
    for &seed in &vote.seeds {
        let index = seed as usize;
        if processed[index] {
            continue;
        }
        let segment = edge_linking(collection, &mut processed, seed, params, &voter_counts);
        if segment.len() < params.min_points_segment_candidate {
            continue;
        }
        let received: f32 = segment
            .iter()
            .map(|&id| voter_counts[id as usize] as f32)
            .sum();
        let voted = segment
            .iter()
            .filter(|&&id| voter_counts[id as usize] > 0)
            .count() as f32;
        let average = if voted > 0.0 {
            received * received / voted
        } else {
            0.0
        };
        first_pass.push((average, seed, segment));
    }
    // Ordre déterministe (ADR-0005).
    first_pass.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    first_pass.truncate(params.maximum_nb_candidates_loop_two);

    let mut candidates = Vec::new();
    let mut next_label = 0usize;
    for (_, seed, segment) in first_pass {
        let children = children_of(&segment, vote);
        if children.len() < params.min_points_segment_candidate {
            continue;
        }
        let (filtered, _) = robust_outlier_removal(
            collection,
            &children,
            params.thresh_robust_estimation_of_outer_ellipse,
            true,
            Params::OUTLIER_MAX_ITERATIONS,
            params.seed,
        );
        if filtered.len() < 5 {
            continue;
        }

        let (outer_points, mut ellipse) =
            match ellipse_growing(collection, &filtered, params, next_label) {
                Ok(result) => result,
                Err(_) => continue,
            };
        // Ajustement final sur l'ellipse growing (C++ `ellipseFitting`).
        if let Ok(e) = fit_ellipse(collection, &outer_points) {
            ellipse = e;
        }

        let distances: Vec<f32> = outer_points
            .iter()
            .map(|&id| ellipse.polar_distance(position(collection, id)))
            .collect();
        let sm_final = median(&distances);
        if sm_final > params.thr_median_distance_ellipse {
            continue;
        }
        let perimeter = ellipse.perimeter();
        if perimeter <= 0.0 {
            continue;
        }
        let quality = outer_points.len() as f32 / perimeter;
        let real_size = quality * perimeter * scale;
        if quality <= 0.0
            || quality > 1.1
            || Params::rejects_for_insufficient_outer_points(quality, real_size)
        {
            continue;
        }
        let ratio = ellipse.a / ellipse.b;
        if ratio < Params::AXIS_RATIO_LOOSE_MIN || ratio > Params::AXIS_RATIO_LOOSE_MAX {
            continue;
        }

        let score = children.len();
        let mut candidate = Candidate {
            seed,
            segment,
            children,
            filtered,
            outer_points: outer_points.clone(),
            ellipse,
            score,
            label: Some(next_label),
            quality,
            rings: Vec::new(),
        };
        if !build_rings(collection, vote, &mut candidate, params, true)
            && !build_rings(collection, vote, &mut candidate, params, false)
        {
            continue;
        }
        candidates.push(candidate);
        next_label += 1;
    }
    if candidates.is_empty() {
        return Err(CctagError::Identification("aucun candidat valide".into()));
    }
    Ok(candidates)
}
