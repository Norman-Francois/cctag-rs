//! S7 — Identification par coupes radiales (façon `Identification.cpp`).
//!
//! Le centre approximatif d'un composant est raffiné par recherche sur une
//! grille : on mesure les rayons des `2N` anneaux le long de coupes radiales
//! et on minimise la dispersion inter-coupes. Le matching avec la banque reste
//! identique (distance euclidienne, seuil 0.6, ID 1-based).

use std::f32::consts::TAU;

use crate::detection::Candidate;
use crate::error::{CctagError, Result};
use crate::geom::{Ellipse, Point2};
use crate::imaging::EdgeMap;
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

/// Nombre de coupes radiales par hypothèse de centre.
const CUT_COUNT: usize = 24;
/// Pas d'échantillonnage le long d'une coupe, en pixels.
const SAMPLE_STEP: f32 = 0.5;
/// Separation minimale entre deux crossings consequtifs.
const MIN_CROSSING_SEPARATION: f32 = 2.0;

/// Interpolation bilineaire d'une carte de gradient.
#[inline]
fn sample(map: &EdgeMap, x: f32, y: f32) -> f32 {
    if x < 0.0 || y < 0.0 || x >= map.width as f32 - 1.0 || y >= map.height as f32 - 1.0 {
        return 0.0;
    }
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let at = |xx: usize, yy: usize| map.magnitude[yy * map.width as usize + xx];
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// Rayons des crossings sur une coupe radiale.
fn cut_radii(center: Point2, angle: f32, max_radius: f32, map: &EdgeMap) -> Vec<f32> {
    let ct = angle.cos();
    let st = angle.sin();
    let samples: Vec<(f32, f32)> = (2..)
        .map(|i| i as f32 * SAMPLE_STEP)
        .take_while(|&r| r <= max_radius)
        .map(|r| (r, sample(map, center.x + r * ct, center.y + r * st)))
        .collect();
    if samples.len() < 3 {
        return Vec::new();
    }
    let peak = samples.iter().map(|(_, m)| *m).fold(0.0f32, f32::max);
    if peak <= 10.0 {
        return Vec::new();
    }
    let threshold = 0.15 * peak;
    let mut radii = Vec::new();
    for i in 1..samples.len() - 1 {
        let (r, m) = samples[i];
        if m >= threshold
            && m >= samples[i - 1].1
            && m >= samples[i + 1].1
            && radii
                .last()
                .map(|&last: &f32| r - last >= MIN_CROSSING_SEPARATION)
                .unwrap_or(true)
        {
            radii.push(r);
        }
    }
    radii
}

/// Médiane d'une tranche (copie locale, tri déterministe).
fn median(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 0 {
        return f32::NAN;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

/// Résultat d'une hypothèse de centre.
#[derive(Clone, Debug)]
struct CenterHypothesis {
    center: Point2,
    radii: Vec<f32>,
    score: f32,
}

/// Évalue une hypothèse de centre en comparant les coupes radiales.
fn evaluate_center(
    center: Point2,
    max_radius: f32,
    n_rings: usize,
    map: &EdgeMap,
    bank: &MarkerBank,
) -> Option<CenterHypothesis> {
    let mut cuts = Vec::with_capacity(CUT_COUNT);
    for k in 0..CUT_COUNT {
        let angle = (k as f32 + 0.5) * TAU / CUT_COUNT as f32;
        cuts.push(cut_radii(center, angle, max_radius, map));
    }
    let complete = cuts.iter().filter(|c| c.len() >= n_rings).count();
    if complete < CUT_COUNT / 3 {
        return None;
    }

    let mut radii = Vec::with_capacity(n_rings);
    let mut dispersion = 0.0f32;
    for ring in 0..n_rings {
        let values: Vec<f32> = cuts
            .iter()
            .filter_map(|cut| cut.get(ring).copied())
            .collect();
        if values.len() < CUT_COUNT / 4 {
            return None;
        }
        let med = median(&values);
        if !med.is_finite() || med <= 0.0 {
            return None;
        }
        dispersion += values.iter().map(|v| (v - med).abs()).sum::<f32>() / values.len() as f32;
        radii.push(med);
    }
    // Les rayons doivent être strictement croissants et les rapports
    // compatibles avec la banque (0.3 à 0.95 pour inner/outer).
    for pair in radii.windows(2) {
        let ratio = pair[0] / pair[1];
        if !(0.30..=0.95).contains(&ratio) {
            return None;
        }
    }
    // La distance à la banque n'est PAS un critère de rejet : des cibles
    // concentriques simples (non CCTag) doivent rester localisées avec le
    // statut Unidentified. Elle sert seulement à départager les hypothèses.
    let ratios: Vec<f32> = radii.windows(2).map(|w| w[0] / w[1]).collect();
    let (bank_distance, _) = bank.distance(&ratios);
    let bank_bonus = if bank_distance.is_finite() {
        bank_distance.min(2.0) * 0.1
    } else {
        0.2
    };
    let coverage = complete as f32 / CUT_COUNT as f32;
    let score = dispersion / radii.len() as f32 / coverage + bank_bonus;
    Some(CenterHypothesis {
        center,
        radii,
        score,
    })
}

/// Raffine le centre sur une grille deterministe autour de l'estimation.
fn refine_center(
    initial: Point2,
    max_radius: f32,
    n_rings: usize,
    params: &Params,
    map: &EdgeMap,
    bank: &MarkerBank,
) -> Option<CenterHypothesis> {
    let mut best = evaluate_center(initial, max_radius, n_rings, map, bank);
    // Le centre fourni par un arc partiel peut être trop éloigné : balayage
    // grossier sur ±0.45 × rayon avant le raffinement fin.
    if best.is_none() {
        let coarse_step = 0.15 * max_radius;
        for iy in -3i32..=3 {
            for ix in -3i32..=3 {
                let candidate = Point2::new(
                    initial.x + ix as f32 * coarse_step,
                    initial.y + iy as f32 * coarse_step,
                );
                if let Some(hypothesis) = evaluate_center(candidate, max_radius, n_rings, map, bank)
                {
                    if best
                        .as_ref()
                        .map(|current| hypothesis.score < current.score)
                        .unwrap_or(true)
                    {
                        best = Some(hypothesis);
                    }
                }
            }
        }
    }
    let mut best = best?;
    // Grille resserrée : on reste dans le voisinage du composant détecté.
    let mut step = 0.5 * params.imaged_center_neighbour_size * max_radius;
    let grid = params.imaged_center_n_grid_sample as i32;
    for _ in 0..2 {
        let mut local_best = best.clone();
        for iy in -((grid - 1) / 2)..=((grid - 1) / 2) {
            for ix in -((grid - 1) / 2)..=((grid - 1) / 2) {
                if ix == 0 && iy == 0 {
                    continue;
                }
                let candidate = Point2::new(
                    best.center.x + ix as f32 * step,
                    best.center.y + iy as f32 * step,
                );
                if let Some(hypothesis) = evaluate_center(candidate, max_radius, n_rings, map, bank)
                {
                    if hypothesis.score < local_best.score {
                        local_best = hypothesis;
                    }
                }
            }
        }
        if (local_best.center.x - best.center.x).abs() < 0.1
            && (local_best.center.y - best.center.y).abs() < 0.1
        {
            break;
        }
        best = local_best;
        step *= 0.5;
    }
    Some(best)
}

/// Construit un marqueur identifie a partir d'un candidat et de la carte de
/// gradient pleine resolution.
pub fn identify_candidate(
    candidate: &Candidate,
    base_map: &EdgeMap,
    bank: &MarkerBank,
    params: &Params,
    scale: f32,
) -> Result<DetectedMarker> {
    let center_approx = candidate.ellipse.center * scale;
    // Rayon maximal explore : l'ellipse externe estimée peut être partielle,
    // on prend une marge large puis les coupes choisissent les vrais crossings.
    let max_radius = (candidate.ellipse.a * scale * 3.0).max(60.0);

    let mut hypothesis = refine_center(
        center_approx,
        max_radius,
        params.n_circles(),
        params,
        base_map,
        bank,
    );
    // Repli pour une cible partiellement visible : 4 anneaux suffisent à
    // localiser, mais pas à donner un ID (voir plus bas).
    if hypothesis.is_none() {
        hypothesis = refine_center(center_approx, max_radius, 4, params, base_map, bank);
    }
    let hypothesis =
        hypothesis.ok_or_else(|| CctagError::Identification("centre non refine".into()))?;

    let ratios: Vec<f32> = hypothesis.radii.windows(2).map(|w| w[0] / w[1]).collect();
    // Un ID n'est fiable que si les 2N anneaux ont été mesurés.
    let id = if hypothesis.radii.len() == params.n_circles() {
        bank.identify(&ratios).ok()
    } else {
        None
    };
    let status = if id.is_some() {
        DetectionStatus::Reliable
    } else {
        DetectionStatus::Unidentified
    };

    let flat = (candidate.ellipse.b / candidate.ellipse.a).clamp(0.25, 1.0);
    let ellipses = hypothesis
        .radii
        .iter()
        .map(|&r| Ellipse::new(hypothesis.center, r, r * flat, candidate.ellipse.angle))
        .collect::<Result<Vec<_>>>()?;

    Ok(DetectedMarker {
        id,
        center: hypothesis.center,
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
    fn median_handles_empty() {
        assert!(median(&[]).is_nan());
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    }

    #[test]
    fn cut_radii_finds_peaks() {
        let (width, height) = (128usize, 128usize);
        let mut map = EdgeMap {
            width: width as u32,
            height: height as u32,
            strong: vec![false; width * height],
            weak: vec![false; width * height],
            dx: vec![0.0; width * height],
            dy: vec![0.0; width * height],
            magnitude: vec![0.0; width * height],
        };
        for y in 0..height {
            for x in 0..width {
                let r = ((x as f32 - 64.0).powi(2) + (y as f32 - 64.0).powi(2)).sqrt();
                if (r - 20.0).abs() < 0.5 || (r - 40.0).abs() < 0.5 {
                    map.magnitude[y * width + x] = 200.0;
                }
            }
        }
        let radii = cut_radii(Point2::new(64.0, 64.0), 0.0, 60.0, &map);
        assert!(radii.len() >= 2);
        assert!((radii[0] - 20.0).abs() < 1.0);
    }
}
