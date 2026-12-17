//! S7 — Identification par mesures radiales et matching de la banque.
//!
//! Le C++ utilise des coupes radiales aléatoires et une optimisation LM du
//! centre. Ici on utilise un histogramme radial déterministe des points de
//! contour : cela supprime le RNG global et conserve la compatibilité des IDs
//! (voir ADR-0005 et ADR-0013).

use nalgebra::DMatrix;

use crate::error::{CctagError, Result};
use crate::geom::{Ellipse, Point2};
use crate::imaging::EdgePointCollection;
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

use crate::detection::Candidate;

/// Points nécessaires pour former un anneau fiable.
const MIN_POINTS_PER_RING: usize = 3;

/// Ajuste un cercle aux moindres carrés (normal equations).
fn fit_circle(points: &[Point2]) -> Option<Point2> {
    if points.len() < 4 {
        return None;
    }
    let n = points.len();
    let mut a = DMatrix::<f32>::zeros(n, 3);
    let mut b = DMatrix::<f32>::zeros(n, 1);
    for (i, p) in points.iter().enumerate() {
        a[(i, 0)] = 2.0 * p.x;
        a[(i, 1)] = 2.0 * p.y;
        a[(i, 2)] = 1.0;
        b[(i, 0)] = p.x * p.x + p.y * p.y;
    }
    let normal = a.transpose() * &a;
    let rhs = a.transpose() * b;
    let solution = normal.lu().solve(&rhs)?;
    Some(Point2::new(solution[0], solution[1]))
}

/// Raffine le centre commun en ajustant chaque anneau détecté.
fn refine_center(points: &[Point2], initial: Point2) -> Point2 {
    let mut center = initial;
    for _ in 0..5 {
        let mut rings: Vec<Vec<Point2>> = Vec::new();
        let mut sorted: Vec<(f32, Point2)> = points
            .iter()
            .map(|p| (p.distance_squared(center).sqrt(), *p))
            .collect();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut current = Vec::new();
        let mut last = 0.0f32;
        for (radius, point) in sorted {
            if !current.is_empty() && radius - last > 0.5 {
                rings.push(std::mem::take(&mut current));
            }
            current.push(point);
            last = radius;
        }
        if !current.is_empty() {
            rings.push(current);
        }

        let mut weighted_center = Point2::new(0.0, 0.0);
        let mut weight = 0.0f32;
        for ring in rings {
            if ring.len() < MIN_POINTS_PER_RING {
                continue;
            }
            if let Some(c) = fit_circle(&ring) {
                weighted_center = weighted_center + c * (ring.len() as f32);
                weight += ring.len() as f32;
            }
        }
        if weight <= 0.0 {
            break;
        }
        let next = weighted_center * (1.0 / weight);
        let moved = next.distance_squared(center);
        center = next;
        if moved < 0.02 {
            break;
        }
    }
    center
}

/// k-means 1D déterministe sur les rayons, avec initialisation par quantiles.
fn cluster_radii(mut values: Vec<f32>, k: usize) -> Vec<f32> {
    values.sort_by(|a, b| a.total_cmp(b));
    if values.is_empty() || k == 0 {
        return Vec::new();
    }
    let k = k.min(values.len());
    let mut centers: Vec<f32> = (0..k)
        .map(|i| values[(i * values.len() + values.len() / 2) / k])
        .collect();
    for _ in 0..25 {
        let mut sums = vec![0.0f32; k];
        let mut counts = vec![0usize; k];
        for &value in &values {
            let best = centers
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (value - **a).abs().total_cmp(&(value - **b).abs()))
                .unwrap()
                .0;
            sums[best] += value;
            counts[best] += 1;
        }
        let mut changed = false;
        for i in 0..k {
            if counts[i] > 0 {
                let mean = sums[i] / counts[i] as f32;
                if (mean - centers[i]).abs() > 1e-4 {
                    changed = true;
                }
                centers[i] = mean;
            }
        }
        if !changed {
            break;
        }
    }
    centers.sort_by(|a, b| a.total_cmp(b));
    centers
}

/// Mesure le centre et les rayons des anneaux concentriques.
pub fn measure_rings(
    candidate: &Candidate,
    collection: &EdgePointCollection,
    params: &Params,
) -> (Point2, Vec<f32>) {
    let mut ids = Vec::new();
    ids.extend_from_slice(&candidate.filtered);
    ids.extend_from_slice(&candidate.segment);
    ids.extend_from_slice(&candidate.children);
    ids.sort_unstable();
    ids.dedup();

    let points: Vec<Point2> = ids
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            Point2::new(p.x, p.y)
        })
        .collect();
    if points.len() < MIN_POINTS_PER_RING * 2 {
        return (candidate.ellipse.center, Vec::new());
    }

    let center = refine_center(&points, candidate.ellipse.center);
    let radii: Vec<f32> = points
        .iter()
        .map(|p| p.distance_squared(center).sqrt())
        .filter(|&r| r >= 1.0)
        .collect();
    let rings = cluster_radii(radii, params.n_circles());
    (center, rings)
}

/// Ancienne API : rayons normalisés (conservée pour les tests).
pub fn radial_rings(
    candidate: &Candidate,
    collection: &EdgePointCollection,
    params: &Params,
) -> Vec<f32> {
    let (_, rings) = measure_rings(candidate, collection, params);
    rings
}

/// Construit un marqueur détecté à partir d'un candidat.
pub fn identify_candidate(
    candidate: &Candidate,
    collection: &EdgePointCollection,
    bank: &MarkerBank,
    params: &Params,
) -> Result<DetectedMarker> {
    let (center, rings) = measure_rings(candidate, collection, params);
    if rings.len() < 2 {
        return Err(CctagError::Identification("pas assez d'anneaux".into()));
    }
    let ratios: Vec<f32> = rings.windows(2).map(|w| w[0] / w[1]).collect();
    let id = bank.identify(&ratios).ok();
    let status = if id.is_some() && rings.len() >= params.n_circles().saturating_sub(1) {
        DetectionStatus::Reliable
    } else {
        DetectionStatus::Unidentified
    };

    let (a, b) = (candidate.ellipse.a, candidate.ellipse.b);
    let max_radius = rings.last().copied().unwrap_or(1.0).max(1.0);
    let ellipses: Vec<Ellipse> = rings
        .iter()
        .map(|&r| {
            Ellipse::new(
                center,
                a * r / max_radius,
                b * r / max_radius,
                candidate.ellipse.angle,
            )
        })
        .collect::<Result<_>>()?;

    Ok(DetectedMarker {
        id,
        center,
        ellipses,
        homography: [0.0; 9],
        pyramid_level: 0,
        scale: 1.0,
        quality: candidate.quality,
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clusters_quantiles() {
        let values = vec![4.0, 4.4, 5.6, 8.0, 13.0, 26.0];
        let centers = cluster_radii(values, 6);
        assert_eq!(centers.len(), 6);
        assert!((centers[0] - 4.0).abs() < 0.5);
        assert!((centers[5] - 26.0).abs() < 0.5);
    }

    #[test]
    fn fits_a_circle() {
        let points: Vec<Point2> = (0..36)
            .map(|k| {
                let t = k as f32 * std::f32::consts::TAU / 36.0;
                Point2::new(10.0 + 5.0 * t.cos(), 7.0 + 5.0 * t.sin())
            })
            .collect();
        let center = fit_circle(&points).unwrap();
        assert!((center.x - 10.0).abs() < 0.1);
        assert!((center.y - 7.0).abs() < 0.1);
    }
}
