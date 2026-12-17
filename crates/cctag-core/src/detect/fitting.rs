//! Ajustement d'ellipse par moindres carrés algébriques + SVD (S4).
//!
//! On évite l'éigendécomposition non symétrique de Fitzgibbon : le vecteur
//! singulier droit associé à la plus petite valeur singulière de la matrice
//! de conception donne une conique valide, puis on raffine la géométrie.

use nalgebra::{DMatrix, Matrix3, Vector6};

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
    fn median_is_deterministic() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
    }
}
