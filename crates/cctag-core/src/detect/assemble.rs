//! S5 — Assemblage de deux segments complémentaires (port de `isAnotherSegment`).

use rand::{rngs::SmallRng, SeedableRng};

use crate::geom::Point2;
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{fit_ellipse, median};
use super::flow::{build_rings, Candidate};
use super::vote::VoteResult;

fn median_polar(
    collection: &EdgePointCollection,
    ids: &[u32],
    ellipse: &crate::geom::Ellipse,
) -> f32 {
    let distances: Vec<f32> = ids
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            ellipse.polar_distance(Point2::new(p.x, p.y))
        })
        .collect();
    median(&distances)
}

/// Tente d'assembler le candidat `j` au candidat `i`.
fn is_another_segment(
    first: &Candidate,
    second: &Candidate,
    collection: &EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
) -> Option<(crate::geom::Ellipse, Vec<u32>, Vec<Vec<u32>>)> {
    let reference = median_polar(collection, &first.outer_points, &first.ellipse);
    if !reference.is_finite() {
        return None;
    }

    let mut rng = SmallRng::seed_from_u64(params.seed.wrapping_add(first.seed as u64));
    let mut best = (
        f32::INFINITY,
        crate::geom::Ellipse::circle(Point2::default(), 1.0).ok()?,
    );

    for _ in 0..100 {
        let mut subset = Vec::with_capacity(8);
        for _ in 0..4 {
            if first.outer_points.is_empty() {
                return None;
            }
            let index = rng.next_range(first.outer_points.len() as u64) as usize;
            subset.push(first.outer_points[index]);
        }
        for _ in 0..4 {
            if second.outer_points.is_empty() {
                return None;
            }
            let index = rng.next_range(second.outer_points.len() as u64) as usize;
            subset.push(second.outer_points[index]);
        }
        subset.sort_unstable();
        subset.dedup();
        if let Ok(ellipse) = fit_ellipse(collection, &subset) {
            let ratio = ellipse.a / ellipse.b;
            if !(0.125..=8.0).contains(&ratio) {
                continue;
            }
            let s1 = median_polar(collection, &first.outer_points, &ellipse);
            let s2 = median_polar(collection, &second.outer_points, &ellipse);
            let score = s1 + s2;
            if score < best.0 {
                best = (score, ellipse);
            }
        }
    }
    let (score, _ellipse) = best;
    if !score.is_finite() || score >= 6.0 * reference {
        return None;
    }

    let mut merged = first.outer_points.clone();
    merged.extend_from_slice(&second.outer_points);
    merged.sort_unstable();
    merged.dedup();
    let ellipse = fit_ellipse(collection, &merged).ok()?;
    let quality = merged.len() as f32 / ellipse.perimeter();
    if quality >= 1.1 {
        return None;
    }
    if median_polar(collection, &merged, &ellipse) >= params.thr_median_distance_ellipse {
        return None;
    }

    // Valide les anneaux du second candidat avec la nouvelle ellipse externe.
    let mut second_probe = second.clone();
    second_probe.ellipse = ellipse;
    second_probe.outer_points = second.outer_points.clone();
    if !build_rings(collection, vote, &mut second_probe, params, true)
        && !build_rings(collection, vote, &mut second_probe, params, false)
    {
        return None;
    }

    Some((ellipse, merged, second_probe.rings))
}

/// Assemble les candidats compatibles, dans un ordre déterministe.
pub fn assemble(
    candidates: &mut [Candidate],
    collection: &EdgePointCollection,
    vote: &VoteResult,
    params: &Params,
) {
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
            let first = candidates[i].clone();
            let second = candidates[j].clone();
            if let Some((ellipse, merged, extra_rings)) =
                is_another_segment(&first, &second, collection, vote, params)
            {
                let quality = merged.len() as f32 / ellipse.perimeter();
                candidates[i].ellipse = ellipse;
                candidates[i].outer_points = merged;
                candidates[i].quality = quality;
                for (ring, extra) in candidates[i].rings.iter_mut().zip(extra_rings) {
                    ring.extend(extra);
                    ring.sort_unstable();
                    ring.dedup();
                }
            }
        }
    }
}

trait NextRange {
    fn next_range(&mut self, upper: u64) -> u64;
}

impl NextRange for SmallRng {
    fn next_range(&mut self, upper: u64) -> u64 {
        use rand::Rng;
        self.random_range(0..upper.max(1))
    }
}
