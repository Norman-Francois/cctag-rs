//! S7 — Identification par rectification conique et signaux 1D (CCTag/CVPR 2016).
//!
//! Le centre est optimisé en comparant des signaux d'intensité rectifiés :
//! pour le bon centre, les coupes radiales deviennent identiques après
//! rectification de l'ellipse externe en cercle unité. L'ID est ensuite obtenu
//! en comparant ces signaux aux profils binaires de la banque (distance
//! d'Orazio). C'est le mécanisme de robustesse de l'algorithme original.

use image::GrayImage;
use nalgebra::Matrix3;

use crate::error::{CctagError, Result};
use crate::geom::{Ellipse, Point2};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

/// Nombre d'échantillons par coupe rectifiée (`_sampleCutLength`).
const SIGNAL_LENGTH: usize = 100;
/// Nombre maximal de coupes utilisées pour l'optimisation.
const MAX_CUTS: usize = 16;

/// Interpolation bilinéaire d'une image en niveaux de gris.
fn sample_gray(image: &GrayImage, x: f32, y: f32) -> f32 {
    if x < 0.0 || y < 0.0 || x >= image.width() as f32 - 1.0 || y >= image.height() as f32 - 1.0 {
        return f32::NAN;
    }
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let at = |xx: u32, yy: u32| image.get_pixel(xx, yy).0[0] as f32;
    let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
    let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// Homographie plan → image telle que `center` soit l'origine et que
/// l'ellipse soit le cercle unité (port de
/// `computeHomographyFromEllipseAndImagedCenter`, ADR-0019).
fn homography(ellipse: &Ellipse, center: Point2) -> Matrix3<f32> {
    let q = ellipse.conic();
    let par1 = q[(0, 0)];
    let par2 = 2.0 * q[(0, 1)];
    let par3 = q[(1, 1)];
    let theta = 0.5 * (par2).atan2(par1 - par3);
    let (ct, st) = (theta.cos(), theta.sin());
    let (cx, cy) = (ellipse.center.x, ellipse.center.y);
    let t_can = Matrix3::new(
        ct,
        st,
        -ct * cx - st * cy,
        -st,
        ct,
        st * cx - ct * cy,
        0.0,
        0.0,
        1.0,
    );
    let t_inv = t_can.try_inverse().unwrap_or_else(Matrix3::identity);
    let xc = t_can[(0, 0)] * center.x + t_can[(0, 1)] * center.y + t_can[(0, 2)];
    let yc = t_can[(1, 0)] * center.x + t_can[(1, 1)] * center.y + t_can[(1, 2)];

    let (q11, q22, q33) = (
        1.0 / (ellipse.a * ellipse.a),
        1.0 / (ellipse.b * ellipse.b),
        -1.0,
    );
    let mut base = Matrix3::new(
        q33,
        q22 * xc * yc,
        -q33 * xc,
        0.0,
        -q11 * xc * xc - q33,
        -q33 * yc,
        -q11 * xc,
        q22 * yc,
        -q33,
    );
    for column in 0..3 {
        let scale = match column {
            0 => ((q22 * q33 / q11) * (q11 * xc * xc + q22 * yc * yc + q33)).sqrt(),
            1 => q33,
            _ => (-(q22) * (q11 * xc * xc + q33)).sqrt(),
        };
        if scale.is_finite() && scale.abs() > f32::EPSILON {
            for row in 0..3 {
                base[(row, column)] *= scale;
            }
        }
    }
    t_inv * base
}

/// Signal 1D rectifié d'une coupe, de `center` vers `outer`.
fn cut_signal(
    image: &GrayImage,
    ellipse: &Ellipse,
    center: Point2,
    outer: Point2,
    params: &Params,
) -> Option<Vec<f32>> {
    let homography = homography(ellipse, center);
    let inverse = homography.try_inverse()?;
    let apply = |matrix: &Matrix3<f32>, p: Point2| -> Point2 {
        let x = matrix[(0, 0)] * p.x + matrix[(0, 1)] * p.y + matrix[(0, 2)];
        let y = matrix[(1, 0)] * p.x + matrix[(1, 1)] * p.y + matrix[(1, 2)];
        let w = matrix[(2, 0)] * p.x + matrix[(2, 1)] * p.y + matrix[(2, 2)];
        if w.abs() < 1e-12 {
            Point2::new(f32::NAN, f32::NAN)
        } else {
            Point2::new(x / w, y / w)
        }
    };
    let back_project = |p: Point2| apply(&inverse, p);
    let target = back_project(outer);
    if target.norm_squared() < 1e-6 {
        return None;
    }
    let start_sig = if params.n_crowns == 4 { 0.26 } else { 0.25 };
    let mut signal = Vec::with_capacity(SIGNAL_LENGTH);
    for i in 0..SIGNAL_LENGTH {
        let u = i as f32 / (SIGNAL_LENGTH - 1) as f32;
        let t = start_sig + (1.0 - start_sig) * u;
        let q = target * t;
        let image_point = apply(&homography, q);
        let value = sample_gray(image, image_point.x, image_point.y);
        if !value.is_finite() {
            return None;
        }
        signal.push(value);
    }
    Some(signal)
}

/// Coût moyen des différences au carré entre toutes les paires de coupes.
fn signals_cost(signals: &[Vec<f32>], begin: usize) -> f32 {
    let mut total = 0.0f32;
    let mut pairs = 0usize;
    for i in 0..signals.len() {
        for j in i + 1..signals.len() {
            for k in begin..signals[i].len() {
                let d = signals[i][k] - signals[j][k];
                total += d * d;
                pairs += 1;
            }
        }
    }
    if pairs == 0 {
        return f32::INFINITY;
    }
    total / pairs as f32
}

/// Données d'identification préparées en pleine résolution (S6).
#[derive(Clone, Debug)]
pub struct PreparedMarker {
    /// Ellipse externe ré-ajustée au niveau 0.
    pub ellipse: Ellipse,
    /// Points de contour sur l'ellipse externe, en coordonnées image d'origine.
    pub outer_points: Vec<Point2>,
    /// Qualité du candidat initial.
    pub quality: f32,
}

/// Sélectionne des points externes répartis angulairement.
fn select_outer_points(points: &[Point2], center: Point2, count: usize) -> Vec<Point2> {
    let mut points: Vec<Point2> = points
        .iter()
        .copied()
        .filter(|p| p.distance_squared(center) > 1.0)
        .collect();
    points.sort_by(|a, b| (*a - center).angle().total_cmp(&(*b - center).angle()));
    let step = (points.len() / count).max(1);
    points.into_iter().step_by(step).take(count).collect()
}

/// Optimise le centre par grilles grossières→fines, comme `refineConicFamilyGlob`.
///
/// Le code C++ actif n'utilise pas de LM (le paramètre `_useLMDif` est
/// vestigial) : il réduit `neighbourSize` de moitié jusqu'à 0,02 px (ADR-0022).
fn optimize_center(
    image: &GrayImage,
    ellipse: &Ellipse,
    initial: Point2,
    outer: &[Point2],
    params: &Params,
) -> Option<(Point2, Vec<Vec<f32>>, f32)> {
    let begin = 0usize;
    let grid = params.imaged_center_n_grid_sample as i32;
    let half = (grid - 1) / 2;
    let max_semi_axis = ellipse.a.max(ellipse.b);
    let mut neighbour_size = params.imaged_center_neighbour_size;
    let mut center = initial;

    while neighbour_size * max_semi_axis > 0.02 {
        let width = neighbour_size * max_semi_axis;
        let step = width / (grid - 1) as f32;
        let mut best: Option<(Point2, f32)> = None;
        for iy in -half..=half {
            for ix in -half..=half {
                let candidate =
                    Point2::new(center.x + ix as f32 * step, center.y + iy as f32 * step);
                let signals: Vec<Vec<f32>> = outer
                    .iter()
                    .filter_map(|&p| cut_signal(image, ellipse, candidate, p, params))
                    .collect();
                if signals.len() < 3 {
                    continue;
                }
                let cost = signals_cost(&signals, begin);
                if cost.is_finite()
                    && best
                        .as_ref()
                        .map(|(_, current)| cost < *current)
                        .unwrap_or(true)
                {
                    best = Some((candidate, cost));
                }
            }
        }
        let (next_center, _) = best?;
        center = next_center;
        neighbour_size /= half.max(1) as f32;
    }

    let signals: Vec<Vec<f32>> = outer
        .iter()
        .filter_map(|&p| cut_signal(image, ellipse, center, p, params))
        .collect();
    if signals.len() < 3 {
        return None;
    }
    let cost = signals_cost(&signals, begin);
    Some((center, signals, cost))
}

/// Statistiques d'un signal utilisées par la distance d'Orazio.
fn signal_statistics(signal: &[f32]) -> Option<(f32, f32, f32)> {
    let tail_start = 30usize.min(signal.len().saturating_sub(1));
    let tail = &signal[tail_start..];
    if tail.len() < 4 {
        return None;
    }
    let mean = tail.iter().sum::<f32>() / tail.len() as f32;
    let variance = tail.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / tail.len() as f32;
    if variance <= 1e-6 {
        return None;
    }
    let mut below_sum = 0.0;
    let mut below_count = 0usize;
    let mut above_sum = 0.0;
    let mut above_count = 0usize;
    let mut seen_below = false;
    for &value in signal {
        if !seen_below && value < mean {
            seen_below = true;
        }
        if seen_below {
            if value < mean {
                below_sum += value;
                below_count += 1;
            } else {
                above_sum += value;
                above_count += 1;
            }
        }
    }
    if below_count == 0 || above_count == 0 {
        return None;
    }
    Some((
        below_sum / below_count as f32,
        above_sum / above_count as f32,
        variance,
    ))
}

/// Probabilité d'un ID pour un signal, `exp(-distance d'Orazio)`.
fn orazio_probability(signal: &[f32], signature: &[f32], params: &Params) -> f32 {
    let (mub, muw, variance) = match signal_statistics(signal) {
        Some(values) => values,
        None => return 0.0,
    };
    let start_sig = if params.n_crowns == 4 { 0.26 } else { 0.25 };
    let step = (1.0 - start_sig) / (signal.len() - 1) as f32;
    let mut distance = 0.0f32;
    for (index, &value) in signal.iter().enumerate() {
        let x = start_sig + index as f32 * step;
        let crossings = signature.iter().filter(|&&r| 1.0 / r <= x).count();
        let target = if crossings % 2 == 0 { 1.0 } else { -1.0 };
        let delta = if target < 0.0 {
            (value - mub).max(0.0)
        } else {
            (value - muw).min(0.0)
        };
        distance += delta * delta / (2.0 * variance);
    }
    // CCTag somme les peines sur 100 échantillons ; on normalise pour éviter
    // un sous-dépassement de `exp` (ADR-0023).
    (-(distance / signal.len() as f32)).exp()
}

/// Construit un marqueur identifié à partir de données préparées au niveau 0.
pub fn identify_prepared(
    prepared: &PreparedMarker,
    image: &GrayImage,
    bank: &MarkerBank,
    params: &Params,
) -> Result<DetectedMarker> {
    let ellipse = prepared.ellipse;
    let outer = select_outer_points(
        &prepared.outer_points,
        ellipse.center,
        params.num_cuts_in_ident_step.min(MAX_CUTS),
    );
    if outer.len() < 3 {
        return Err(CctagError::Identification("pas assez de coupes".into()));
    }

    let optimized = optimize_center(image, &ellipse, ellipse.center, &outer, params);
    let (center, signals, cost) = optimized
        .ok_or_else(|| CctagError::Identification("optimisation du centre échouée".into()))?;
    let mut optimized_ellipse = ellipse;
    optimized_ellipse.center = center;

    // `orazioDistanceRobust` : chaque coupe vote pour l'ID le plus probable,
    // puis on garde l'ID qui rassemble le plus de coupes et on moyenne ses
    // probabilités (seuil `_minIdentProba`, ADR-0023).
    let mut votes = vec![0usize; bank.len()];
    let mut probabilities = vec![0.0f32; bank.len()];
    for signal in &signals {
        let mut best = (0.0f32, 0usize);
        for (index, signature) in bank.signatures().iter().enumerate() {
            let probability = orazio_probability(signal, signature, params);
            if probability > best.0 {
                best = (probability, index);
            }
        }
        votes[best.1] += 1;
        probabilities[best.1] += best.0;
    }
    let index = votes
        .iter()
        .enumerate()
        .max_by_key(|(_, &count)| count)
        .map(|(index, _)| index)
        .unwrap_or(0);
    let score = if votes[index] > 0 {
        probabilities[index] / votes[index] as f32
    } else {
        0.0
    };

    // Residual normalisé par le contraste du barcode médian (CCTag).
    let mut barcode = vec![0.0f32; SIGNAL_LENGTH];
    for sample in 0..SIGNAL_LENGTH {
        let mut values: Vec<f32> = signals
            .iter()
            .filter_map(|signal| signal.get(sample).copied())
            .collect();
        values.sort_by(|a, b| a.total_cmp(b));
        barcode[sample] = values.get(values.len() / 2).copied().unwrap_or(0.0);
    }
    let magnitude = barcode
        .iter()
        .copied()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    let magnitude = (magnitude.1 - magnitude.0).abs().max(1e-6);
    let residual = cost.sqrt() / magnitude;

    let id = if score > params.min_ident_proba
        && residual <= 2.7
        && votes[index] >= (signals.len() + 1) / 2
    {
        Some(index + 1)
    } else {
        None
    };

    let outer_radius = optimized_ellipse.a;
    let bank_signature = bank.signature(index).unwrap_or(&[]);
    let mut radii = vec![outer_radius];
    for &ratio in bank_signature.iter().rev() {
        let next = radii.last().copied().unwrap_or(outer_radius) * ratio;
        radii.push(next);
    }
    radii.reverse();
    let flat = (optimized_ellipse.b / optimized_ellipse.a).clamp(0.25, 1.0);
    let ellipses = radii
        .iter()
        .map(|&r| Ellipse::new(center, r, r * flat, optimized_ellipse.angle))
        .collect::<Result<Vec<_>>>()?;

    Ok(DetectedMarker {
        id,
        center,
        ellipses,
        homography: [0.0; 9],
        pyramid_level: 0,
        scale: 1.0,
        quality: 1.0 / residual.max(1e-6),
        status: if id.is_some() {
            DetectionStatus::Reliable
        } else {
            DetectionStatus::Unidentified
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orazio_rejects_flat_signal() {
        let signal = vec![100.0; SIGNAL_LENGTH];
        assert_eq!(
            orazio_probability(&signal, &[0.9, 0.8, 0.7, 0.6, 0.5], &Params::default()),
            0.0
        );
    }

    #[test]
    fn cut_signal_sampling() {
        let image = GrayImage::from_pixel(64, 64, image::Luma([128]));
        let ellipse = Ellipse::new(Point2::new(32.0, 32.0), 20.0, 20.0, 0.0).unwrap();
        let signal = cut_signal(
            &image,
            &ellipse,
            Point2::new(32.0, 32.0),
            Point2::new(52.0, 32.0),
            &Params::default(),
        )
        .unwrap();
        assert_eq!(signal.len(), SIGNAL_LENGTH);
        assert!(signal.iter().all(|&v| (v - 128.0).abs() < 1.0));
    }
}
