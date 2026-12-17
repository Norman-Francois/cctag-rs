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

use super::fitting::{fit_ellipse, median};
use super::vote::VoteResult;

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
    /// Ellipse externe estimée.
    pub ellipse: Ellipse,
    /// Nombre de points enfants : score du candidat.
    pub score: usize,
    /// Étiquette de segment partagé.
    pub label: Option<usize>,
    /// Fraction du périmètre de l'ellipse couverte.
    pub quality: f32,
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

/// Élimination d'outliers par distance médiane itérative (ADR-0013).
fn outlier_removal(
    collection: &EdgePointCollection,
    ids: &[EdgeId],
    threshold: f32,
) -> Vec<EdgeId> {
    let mut current = ids.to_vec();
    for _ in 0..Params::OUTLIER_MAX_ITERATIONS {
        if current.len() < 5 {
            return Vec::new();
        }
        let ellipse = match fit_ellipse(collection, &current) {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };
        let distances: Vec<f32> = current
            .iter()
            .map(|&id| ellipse.radial_distance(position(collection, id)).abs())
            .collect();
        let med = median(&distances);
        let previous_len = current.len();
        let keep: Vec<EdgeId> = current
            .iter()
            .copied()
            .zip(distances)
            .filter(|(_, d)| *d <= threshold && *d <= 3.0 * med)
            .map(|(id, _)| id)
            .collect();
        if keep.len() >= previous_len {
            return keep;
        }
        current = keep;
    }
    current
}

/// Fraction du tour de l'ellipse couverte par les points (36 bins angulaires).
/// CCTag définit la qualité comme une fraction du périmètre ; avec des points
/// échantillonnés, la couverture angulaire en est une approximation robuste.
pub(crate) fn angular_coverage(
    collection: &EdgePointCollection,
    ids: &[EdgeId],
    center: Point2,
) -> f32 {
    const BINS: usize = 36;
    let mut occupied = [false; BINS];
    for &id in ids {
        let p = collection.get(id);
        let angle = (p.y - center.y).atan2(p.x - center.x).rem_euclid(TAU);
        let bin = (angle / TAU * BINS as f32) as usize % BINS;
        occupied[bin] = true;
    }
    occupied.iter().filter(|&&seen| seen).count() as f32 / BINS as f32
}

/// Vérifie qu'un point a un gradient compatible avec une ellipse (radial).
fn gradient_consistent(ellipse: &Ellipse, point: &crate::geom::EdgePoint) -> bool {
    if point.magnitude <= 0.0 {
        return false;
    }
    let dx = point.x - ellipse.center.x;
    let dy = point.y - ellipse.center.y;
    let r = dx.hypot(dy);
    if r <= f32::EPSILON {
        return false;
    }
    let alignment = (point.gx * dx + point.gy * dy).abs() / (point.magnitude * r);
    alignment > 0.5
}

/// Fait croître l'ellipse en ajoutant les points proches de son contour.
fn grow_ellipse(
    collection: &EdgePointCollection,
    initial: &[EdgeId],
    params: &Params,
) -> Result<Ellipse> {
    let mut ellipse = fit_ellipse(collection, initial)?;
    for _ in 0..4 {
        let mut points = Vec::new();
        for id in 0..collection.len() as EdgeId {
            let p = collection.get(id);
            let distance = ellipse.radial_distance(position(collection, id));
            if distance.abs() <= params.ellipse_growing_elliptic_hull_width
                && gradient_consistent(&ellipse, p)
            {
                points.push(id);
            }
        }
        if points.len() < 5 {
            break;
        }
        match fit_ellipse(collection, &points) {
            Ok(next) => {
                let converged = (next.a - ellipse.a).abs() < 0.1
                    && (next.b - ellipse.b).abs() < 0.1
                    && (next.center.x - ellipse.center.x).abs() < 0.1
                    && (next.center.y - ellipse.center.y).abs() < 0.1;
                ellipse = next;
                if converged {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    Ok(ellipse)
}

/// Construit les candidats à partir des seeds du vote.
pub fn build_candidates(
    collection: &mut EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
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
        let filtered = outlier_removal(
            collection,
            &children,
            params.thresh_robust_estimation_of_outer_ellipse,
        );
        if filtered.len() < 5 {
            continue;
        }

        let mut ellipse = match grow_ellipse(collection, &filtered, params) {
            Ok(e) => e,
            Err(_) => continue,
        };
        // Ajustement final sur les points filtrés.
        if let Ok(e) = fit_ellipse(collection, &filtered) {
            ellipse = e;
        }

        let distances: Vec<f32> = filtered
            .iter()
            .map(|&id| ellipse.radial_distance(position(collection, id)).abs())
            .collect();
        let sm_final = median(&distances);
        if sm_final > params.thr_median_distance_ellipse {
            continue;
        }
        let perimeter = ellipse.perimeter();
        if perimeter <= 0.0 {
            continue;
        }
        let quality = angular_coverage(collection, &filtered, ellipse.center);
        if quality <= 0.0 || quality > 1.1 {
            continue;
        }
        let ratio = ellipse.a / ellipse.b;
        if ratio < Params::AXIS_RATIO_LOOSE_MIN || ratio > Params::AXIS_RATIO_LOOSE_MAX {
            continue;
        }

        let score = children.len();
        candidates.push(Candidate {
            seed,
            segment,
            children,
            filtered,
            ellipse,
            score,
            label: Some(next_label),
            quality,
        });
        next_label += 1;
    }
    if candidates.is_empty() {
        return Err(CctagError::Identification("aucun candidat valide".into()));
    }
    Ok(candidates)
}
