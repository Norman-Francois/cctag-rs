//! S6 — Rétro-projection des candidats des niveaux grossiers vers le niveau 0.
//!
//! Port de `selectEdgePointInEllipticHull` + `outlierRemoval(NO_WEIGHT, 20)` +
//! `ellipseFitting` de `Multiresolution.cpp`.

use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{fit_ellipse, robust_outlier_removal};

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

/// Points de contour du niveau 0 tombant dans le hull elliptique.
pub fn select_edge_points_in_hull(
    collection: &EdgePointCollection,
    ellipse: &Ellipse,
    delta: f32,
) -> Vec<EdgeId> {
    let (inner, outer) = hull(ellipse, delta);
    let mut out = Vec::new();
    for id in 0..collection.len() as EdgeId {
        let point = collection.get(id);
        let position = Point2::new(point.x, point.y);
        if !outer.contains(position) || inner.contains(position) {
            continue;
        }
        // Le gradient doit être opposé au vecteur centre → point (CCTag).
        let dx = ellipse.center.x - point.x;
        let dy = ellipse.center.y - point.y;
        if point.gx * dx + point.gy * dy < 0.0 {
            out.push(id);
        }
    }
    out
}

/// Ré-ajuste l'ellipse externe sur l'image pleine résolution.
pub fn refine_outer_ellipse(
    level0: &EdgePointCollection,
    scaled_ellipse: &Ellipse,
    scale: f32,
    params: &Params,
) -> Option<Ellipse> {
    let points = select_edge_points_in_hull(level0, scaled_ellipse, scale);
    if points.len() < 5 {
        return None;
    }
    let (filtered, _) = robust_outlier_removal(
        level0,
        &points,
        Params::RETRO_OUTLIER_THRESHOLD,
        false,
        Params::OUTLIER_MAX_ITERATIONS,
        params.seed.wrapping_add(1),
    );
    if filtered.len() < 5 {
        return None;
    }
    fit_ellipse(level0, &filtered).ok()
}
