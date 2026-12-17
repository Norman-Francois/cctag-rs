//! Ajustement d'ellipse par moindres carrés algébriques + SVD (S4).
//!
//! On évite l'éigendécomposition non symétrique de Fitzgibbon : le vecteur
//! singulier droit associé à la plus petite valeur singulière de la matrice
//! de conception donne une conique valide, puis on raffine la géométrie.

use nalgebra::{DMatrix, Matrix3, Matrix5, Vector5, Vector6};
use rand::{rngs::SmallRng, SeedableRng};

use crate::error::Result;
use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;

/// Médiane d'une tranche (copie, tri déterministe).
pub fn median(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

/// Ajuste une ellipse aux points donnés. Les points sont centrés avant la
/// construction de la matrice de conception pour améliorer le conditionnement.
pub fn fit_ellipse(collection: &EdgePointCollection, ids: &[EdgeId]) -> Result<Ellipse> {
    if ids.len() < 5 {
        return Err(crate::error::CctagError::EllipseFitting(
            "moins de 5 points".into(),
        ));
    }
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for &id in ids {
        let p = collection.get(id);
        cx += p.x;
        cy += p.y;
    }
    cx /= ids.len() as f32;
    cy /= ids.len() as f32;

    let n = ids.len();
    let mut design = DMatrix::<f32>::zeros(n, 6);
    for (row, &id) in ids.iter().enumerate() {
        let p = collection.get(id);
        let (x, y) = (p.x - cx, p.y - cy);
        design[(row, 0)] = x * x;
        design[(row, 1)] = x * y;
        design[(row, 2)] = y * y;
        design[(row, 3)] = x;
        design[(row, 4)] = y;
        design[(row, 5)] = 1.0;
    }

    let svd = design.svd(true, true);
    let v_t = svd
        .v_t
        .ok_or_else(|| crate::error::CctagError::EllipseFitting("SVD échouée".into()))?;
    let v = v_t.transpose();

    // Borne de plausibilité : une ellipse ajustée ne peut pas dépasser de
    // beaucoup l'enveloppe des points (évite les coniques dégénérées du SVD).
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &id in ids {
        let p = collection.get(id);
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let diagonal = (max_x - min_x).hypot(max_y - min_y).max(1.0);

    // On essaie les vecteurs singuliers droits des plus petites valeurs
    // singulières jusqu'à obtenir une ellipse cohérente avec les points.
    for column in (0..v.ncols()).rev().take(3) {
        let mut coeff = Vector6::<f32>::zeros();
        for row in 0..6 {
            coeff[row] = v[(row, column)];
        }
        // Le vecteur singulier droit est défini à un signe près.
        if coeff[0] < 0.0 {
            coeff = -coeff;
        }
        let (a, b, c) = (coeff[0], coeff[1], coeff[2]);
        if 4.0 * a * c - b * b <= 0.0 {
            continue;
        }
        let (d, e, f) = (coeff[3], coeff[4], coeff[5]);
        let d_global = d - 2.0 * a * cx - b * cy;
        let e_global = e - b * cx - 2.0 * c * cy;
        let f_global = a * cx * cx + b * cx * cy + c * cy * cy + d * cx + e * cy + f;
        let conic = Matrix3::new(
            a,
            0.5 * b,
            0.5 * d_global,
            0.5 * b,
            c,
            0.5 * e_global,
            0.5 * d_global,
            0.5 * e_global,
            f_global,
        );
        if let Ok(ellipse) = Ellipse::from_conic(&conic) {
            let distances: Vec<f32> = ids
                .iter()
                .map(|&id| {
                    let p = collection.get(id);
                    ellipse.radial_distance(Point2::new(p.x, p.y)).abs()
                })
                .collect();
            let plausible = ellipse.center.x.is_finite()
                && ellipse.center.y.is_finite()
                && ellipse.a.is_finite()
                && ellipse.b.is_finite()
                && ellipse.a >= 0.5
                && ellipse.b >= 0.5
                && ellipse.a <= 4.0 * diagonal
                && ellipse.b <= 4.0 * diagonal
                && ellipse.center.x >= min_x - 2.0 * diagonal
                && ellipse.center.x <= max_x + 2.0 * diagonal
                && ellipse.center.y >= min_y - 2.0 * diagonal
                && ellipse.center.y <= max_y + 2.0 * diagonal
                && median(&distances) <= (2.0f32).max(0.15 * ellipse.a);
            if plausible {
                return Ok(ellipse);
            }
        }
    }
    Err(crate::error::CctagError::EllipseFitting(
        "aucune conique plausible".into(),
    ))
}

/// Ajuste un cercle aux points (secours quand le fitting elliptique échoue).
pub fn fit_circle(collection: &EdgePointCollection, ids: &[EdgeId]) -> Result<Ellipse> {
    if ids.len() < 3 {
        return Err(crate::error::CctagError::EllipseFitting(
            "moins de 3 points pour un cercle".into(),
        ));
    }
    let n = ids.len();
    let mut a = DMatrix::<f32>::zeros(n, 4);
    for (row, &id) in ids.iter().enumerate() {
        let p = collection.get(id);
        a[(row, 0)] = p.x;
        a[(row, 1)] = p.y;
        a[(row, 2)] = 1.0;
        a[(row, 3)] = p.x * p.x + p.y * p.y;
    }
    let svd = a.svd(true, true);
    let v_t = svd
        .v_t
        .ok_or_else(|| crate::error::CctagError::EllipseFitting("SVD cercle échouée".into()))?;
    let v = v_t.transpose();
    if v.ncols() < 4 {
        return Err(crate::error::CctagError::EllipseFitting(
            "SVD cercle dégénérée".into(),
        ));
    }
    let divisor = v[(3, 3)];
    if divisor.abs() <= f32::EPSILON {
        return Err(crate::error::CctagError::EllipseFitting(
            "cercle dégénéré".into(),
        ));
    }
    let center_x = -0.5 * v[(0, 3)] / divisor;
    let center_y = -0.5 * v[(1, 3)] / divisor;
    let radius_squared = center_x * center_x + center_y * center_y - v[(2, 3)] / divisor;
    if !radius_squared.is_finite() || radius_squared <= 0.0 {
        return Err(crate::error::CctagError::EllipseFitting(
            "rayon de cercle invalide".into(),
        ));
    }
    Ellipse::new(
        Point2::new(center_x, center_y),
        radius_squared.sqrt(),
        radius_squared.sqrt(),
        0.0,
    )
}

/// Port de `innerProdMin` / `isGoodEGPoints` : vrai si l'arc courts-circuité
/// par l'un des produits scalaires de gradients est suffisamment incurvé.
pub fn is_good_eg_points(collection: &EdgePointCollection, ids: &[EdgeId]) -> bool {
    const THR_COS_DIFF_MAX: f32 = 0.25;
    if ids.len() < 5 {
        return false;
    }
    let first = collection.get(ids[0]);
    let g0 = match first.unit_gradient() {
        Some(g) => g,
        None => return false,
    };
    let mut min = 1.1f32;
    let mut p_angle1 = None;
    let mut p1 = ids[0];
    let mut dist_max = 0.0f32;
    for &id in &ids[1..] {
        let p = collection.get(id);
        let g = match p.unit_gradient() {
            Some(g) => g,
            None => return false,
        };
        let inner = g0.0 * g.0 + g0.1 * g.1;
        if inner <= THR_COS_DIFF_MAX {
            return true;
        }
        if inner < min {
            min = inner;
            p_angle1 = Some(id);
        }
        let distance = Point2::new(p.x, p.y)
            .distance_squared(Point2::new(first.x, first.y))
            .sqrt();
        if distance > dist_max {
            dist_max = distance;
            p1 = id;
        }
    }
    let p_angle1 = match p_angle1 {
        Some(id) => id,
        None => return false,
    };
    let gmin = match collection.get(p_angle1).unit_gradient() {
        Some(g) => g,
        None => return false,
    };
    min = 1.0;
    dist_max = 0.0;
    let p1_point = Point2::new(collection.get(p1).x, collection.get(p1).y);
    for &id in ids {
        let p = collection.get(id);
        let g = match p.unit_gradient() {
            Some(g) => g,
            None => return false,
        };
        let inner = gmin.0 * g.0 + gmin.1 * g.1;
        if inner <= THR_COS_DIFF_MAX {
            return true;
        }
        if inner < min {
            min = inner;
        }
        let distance = Point2::new(p.x, p.y).distance_squared(p1_point).sqrt();
        if distance > dist_max {
            dist_max = distance;
        }
    }
    min <= THR_COS_DIFF_MAX
}

/// Élimination d'outliers LMeDs de CCTag, avec RNG local déterministe (ADR-0017).
///
/// Retourne les points retenus et la médiane finale `SmFinal`.
pub fn robust_outlier_removal(
    collection: &EdgePointCollection,
    ids: &[EdgeId],
    threshold: f32,
    weighted: bool,
    max_size: usize,
    seed: u64,
) -> (Vec<EdgeId>, f32) {
    let empty = (Vec::new(), f32::INFINITY);
    if ids.len() < 5 {
        return empty;
    }
    let subsampled: Vec<EdgeId> = if ids.len() <= max_size {
        ids.to_vec()
    } else {
        let step = ids.len() / max_size;
        (0..max_size).map(|k| ids[k * step]).collect()
    };
    if subsampled.len() < 5 {
        return empty;
    }

    let weights: Vec<f32> = subsampled
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            if weighted && p.magnitude > f32::EPSILON {
                255.0 / p.magnitude
            } else {
                1.0
            }
        })
        .collect();
    let samples: Vec<Point2> = subsampled
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            Point2::new(p.x, p.y)
        })
        .collect();

    let mut rng = SmallRng::seed_from_u64(seed);
    let mut best_median = f32::INFINITY;
    let mut best_ellipse: Option<Ellipse> = None;
    let mut counter = 0usize;
    while counter < 70 {
        let picked = rand::seq::index::sample(&mut rng, samples.len(), 5);
        let mut a = Matrix5::<f32>::zeros();
        let mut b = Vector5::<f32>::zeros();
        for row in 0..5 {
            let p = samples[picked.index(row)];
            a[(row, 0)] = p.x * p.x;
            a[(row, 1)] = 2.0 * p.x * p.y;
            a[(row, 2)] = p.y * p.y;
            a[(row, 3)] = 2.0 * p.x;
            a[(row, 4)] = 2.0 * p.y;
            b[row] = -1.0;
        }
        if let Some(solution) = a.lu().solve(&b) {
            if solution[0] * solution[2] - solution[1] * solution[1] > 0.0 {
                // La conique issue du système LMeDs est définie à un facteur
                // près ; on la normalise avant d'en extraire les paramètres.
                let scale = solution[0].abs().max(1e-12);
                let conic = Matrix3::new(
                    solution[0] / scale,
                    solution[1] / scale,
                    solution[3] / scale,
                    solution[1] / scale,
                    solution[2] / scale,
                    solution[4] / scale,
                    solution[3] / scale,
                    solution[4] / scale,
                    1.0 / scale,
                );
                match Ellipse::from_conic(&conic) {
                    Ok(ellipse) => {
                        let ratio = ellipse.a / ellipse.b;
                        if (0.04..=25.0).contains(&ratio) {
                            let mut distances: Vec<f32> = samples
                                .iter()
                                .zip(&weights)
                                .map(|(p, weight)| ellipse.polar_distance(*p) * weight)
                                .collect();
                            let sm = median(&distances);
                            distances.clear();
                            if sm.is_finite() && sm > 1e-6 && sm < best_median {
                                best_median = sm;
                                best_ellipse = Some(ellipse);
                                counter = 0;
                                continue;
                            }
                        }
                    }
                    Err(_) => {}
                }
            }
        }
        counter += 1;
    }

    let ellipse = match best_ellipse {
        Some(ellipse) => ellipse,
        None => return empty,
    };
    let mut kept = Vec::new();
    let mut final_distances = Vec::new();
    for &id in ids {
        let p = collection.get(id);
        let weight = if weighted && p.magnitude > f32::EPSILON {
            255.0 / p.magnitude
        } else {
            1.0
        };
        let distance = ellipse.polar_distance(Point2::new(p.x, p.y)) * weight;
        if distance < threshold * best_median {
            kept.push(id);
            final_distances.push(distance);
        }
    }
    if final_distances.is_empty() {
        return empty;
    }
    (kept, median(&final_distances))
}

/// Ajuste une ellipse à partir de points déjà extraits (sans collection).
pub fn fit_ellipse_points(points: &[Point2]) -> Result<Ellipse> {
    // Petit adaptateur : on construit une collection temporaire.
    let ids: Vec<EdgeId> = (0..points.len() as EdgeId).collect();
    let collection = EdgePointCollection::from_points(
        points.len() as u32 + 1,
        1,
        points
            .iter()
            .map(|p| crate::geom::EdgePoint::new(p.x, p.y, 0.0, 0.0))
            .collect(),
    );
    fit_ellipse(&collection, &ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    fn ellipse_points(center: Point2, a: f32, b: f32, angle: f32) -> Vec<Point2> {
        (0..120)
            .map(|k| {
                let t = k as f32 * TAU / 120.0;
                let ct = t.cos();
                let st = t.sin();
                let ca = angle.cos();
                let sa = angle.sin();
                let u = a * ct;
                let v = b * st;
                Point2::new(center.x + ca * u - sa * v, center.y + sa * u + ca * v)
            })
            .collect()
    }

    #[test]
    fn fits_synthetic_ellipse() {
        let expected = Ellipse::new(Point2::new(50.0, 40.0), 20.0, 8.0, 0.3).unwrap();
        let points = ellipse_points(expected.center, expected.a, expected.b, expected.angle);
        let fitted = fit_ellipse_points(&points).unwrap();
        assert!((fitted.center.x - 50.0).abs() < 0.5);
        assert!((fitted.center.y - 40.0).abs() < 0.5);
        assert!((fitted.a - 20.0).abs() < 0.5);
        assert!((fitted.b - 8.0).abs() < 0.5);
    }

    #[test]
    fn lmeds_removes_outliers() {
        let center = Point2::new(40.0, 30.0);
        let mut points = ellipse_points(center, 12.0, 8.0, 0.2);
        points.extend([
            Point2::new(0.0, 0.0),
            Point2::new(80.0, 60.0),
            Point2::new(5.0, 55.0),
        ]);
        let ids: Vec<EdgeId> = (0..points.len() as EdgeId).collect();
        let collection = EdgePointCollection::from_points(
            81,
            61,
            points
                .iter()
                .map(|p| crate::geom::EdgePoint::new(p.x, p.y, 1.0, 0.0))
                .collect(),
        );
        let (kept, sm) = robust_outlier_removal(&collection, &ids, 5.0, false, 60, 1);
        assert!(kept.len() >= 100);
        assert!(kept.len() < ids.len());
    }

    #[test]
    fn median_is_deterministic() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
    }
}
