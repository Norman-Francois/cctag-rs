//! S6 — Rétro-projection des candidats des niveaux grossiers vers le niveau 0.
//!
//! Port exact de `selectEdgePointInEllipticHull` + `outlierRemoval(NO_WEIGHT, 20)` +
//! `ellipseFitting` de `Multiresolution.cpp`.

use crate::geom::{EdgeId, Ellipse};
use crate::imaging::EdgePointCollection;
use crate::params::Params;

use super::fitting::{fit_ellipse, robust_outlier_removal_with_rng, Pcg32};
use super::flow::hull;

/// Points de contour du niveau 0 tombant dans le hull elliptique (`Multiresolution.cpp:43-170`).
pub fn select_edge_points_in_hull(
    collection: &EdgePointCollection,
    ellipse: &Ellipse,
    delta: f32,
) -> Vec<EdgeId> {
    let (q_in, q_out) = hull(ellipse, delta);
    let mut out = Vec::new();
    let w = collection.width as i32;
    let h = collection.height as i32;

    let mut visit_row = |y: i32| -> bool {
        let i_out = q_out.intersect_horizontal(y as f32);
        let i_in = q_in.intersect_horizontal(y as f32);
        let mut push_span = |x0: i32, x1: i32| {
            for x in x0..=x1 {
                if x < 0 || x >= w || y < 0 || y >= h {
                    continue;
                }
                if let Some(id) = collection.at(x as u32, y as u32) {
                    let point = collection.get(id);
                    let cx = q_in.center.x - point.x;
                    let cy = q_in.center.y - point.y;
                    if point.gx * cx + point.gy * cy < 0.0 {
                        out.push(id);
                    }
                }
            }
        };
        if i_out.len() == 2 && i_in.len() == 2 {
            push_span((i_out[0] as i32).max(0), (i_in[0] as i32).min(w - 1));
            push_span((i_in[1] as i32).max(0), (i_out[1] as i32).min(w - 1));
            true
        } else if i_out.len() == 2 && i_in.len() <= 1 {
            push_span((i_out[0] as i32).max(0), (i_out[1] as i32).min(w - 1));
            true
        } else if i_out.len() == 1 && i_in.is_empty() {
            let x = i_out[0] as i32;
            if x >= 0 && x < w {
                push_span(x, x);
            }
            true
        } else {
            false
        }
    };

    let y_center = ellipse.center.y as i32;
    let max_y = y_center.max(0);
    let min_y = if y_center < h { y_center - 1 } else { h - 1 };
    for y in max_y..h {
        if !visit_row(y) {
            break;
        }
    }
    if min_y >= 0 {
        for y in (0..=min_y).rev() {
            if !visit_row(y) {
                break;
            }
        }
    }
    out
}

/// Ré-ajuste l'ellipse externe et les points filtrés sur l'image pleine résolution.
pub fn refine_outer_ellipse(
    level0: &EdgePointCollection,
    scaled_ellipse: &Ellipse,
    scale: f32,
    rng: &mut Pcg32,
) -> Option<(Ellipse, Vec<EdgeId>)> {
    let points = select_edge_points_in_hull(level0, scaled_ellipse, scale);
    if points.len() < 5 {
        return None;
    }
    let (filtered, _) = robust_outlier_removal_with_rng(
        level0,
        &points,
        Params::RETRO_OUTLIER_THRESHOLD,
        false,
        Params::OUTLIER_MAX_ITERATIONS,
        rng,
    );
    if filtered.len() < 5 {
        return None;
    }
    let ellipse = fit_ellipse(level0, &filtered).ok()?;
    Some((ellipse, filtered))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{EdgePoint, Point2};

    #[test]
    fn select_edge_points_in_hull_does_not_duplicate_center_row() {
        let ellipse = Ellipse::circle(Point2::new(32.0, 32.0), 10.0).unwrap();
        let collection = EdgePointCollection::from_points(
            64,
            64,
            vec![
                EdgePoint::new(22.0, 32.0, -1.0, 0.0),
                EdgePoint::new(42.0, 32.0, 1.0, 0.0),
                EdgePoint::new(32.0, 22.0, 0.0, -1.0),
                EdgePoint::new(32.0, 42.0, 0.0, 1.0),
            ],
        );
        let selected = select_edge_points_in_hull(&collection, &ellipse, 2.0);
        assert_eq!(selected.len(), 4, "duplicate points returned: {selected:?}");
        let mut unique = selected.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), selected.len(), "duplicate IDs: {selected:?}");
    }
}
