//! S3 — Vote sur les lignes de champ du gradient.
//!
//! Pour chaque point, on relie les points de contour situés de part et d'autre
//! le long du gradient (descente de champ), puis on reconstruit une chaîne de
//! `2*N-1` segments. Le dernier point de la chaîne reçoit un vote.

use crate::geom::{EdgeId, EdgePoint};
use crate::imaging::{EdgeMap, EdgePointCollection};
use crate::params::Params;

/// Résultat du vote : seeds, listes de votants et liens avant/après.
#[derive(Clone, Debug)]
pub struct VoteResult {
    /// Points ayant reçu au moins `min_votes_to_select_candidate` votes.
    pub seeds: Vec<EdgeId>,
    /// `voters[id]` = points ayant voté pour `id`.
    pub voters: Vec<Vec<EdgeId>>,
    /// Point précédent le long du champ (sens opposé au gradient).
    pub before: Vec<Option<EdgeId>>,
    /// Point suivant le long du champ (sens du gradient).
    pub after: Vec<Option<EdgeId>>,
}

#[inline]
fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

/// Port de `updateXY` (Bresenham) : avance d'un pixel sur l'axe dominant et,
/// selon l'erreur accumulée, d'un pixel sur l'axe secondaire.
#[inline]
fn update_xy(
    major: &mut i32,
    minor: &mut i32,
    error: &mut f32,
    d_major: f32,
    d_minor: f32,
) -> (i32, i32) {
    let a = (d_minor / d_major).abs();
    let step_major = sign(d_major);
    let step_minor = sign(d_minor);
    *error += a;
    *major += step_major;
    if *error >= 0.5 {
        *minor += step_minor;
        *error -= 1.0;
    }
    (step_major, step_minor)
}

/// Descente de champ fidèle à `gradientDirectionDescent` (`Bresenham.cpp`).
fn field_descent(
    collection: &EdgePointCollection,
    map: &EdgeMap,
    start: EdgeId,
    dir: i32,
    max_steps: usize,
    threshold_squared: f32,
) -> Option<EdgeId> {
    let p = *collection.get(start);
    let (px, py) = (p.x.round() as i32, p.y.round() as i32);
    let w = map.width as i32;
    let h = map.height as i32;
    if px < 0 || py < 0 || px >= w || py >= h {
        return None;
    }
    let original = py as usize * map.width as usize + px as usize;
    let mut dx = dir as f32 * map.dx[original];
    let mut dy = dir as f32 * map.dy[original];
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    let (dx_ref, dy_ref) = (dx, dy);
    let adx = dx.abs();
    let ady = dy.abs();
    let (mut x, mut y) = (px, py);
    let mut error = 0.0f32;
    let mut n = 0usize;

    if ady > adx {
        let _ = update_xy(&mut y, &mut x, &mut error, dy, dx);
        n += 1;
        if x < 0 || x >= w || y < 0 || y >= h {
            return None;
        }
        let cur = y as usize * map.width as usize + x as usize;
        let dx2 = map.dx[cur];
        let dy2 = map.dy[cur];
        if dx2 * dx2 + dy2 * dy2 > threshold_squared {
            let flip = sign(dx2 * dx_ref + dy2 * dy_ref);
            if flip != 0 && dy2 != 0.0 {
                dx = flip as f32 * dx2;
                dy = flip as f32 * dy2;
            }
        }
        let _ = update_xy(&mut y, &mut x, &mut error, dy, dx);
        n += 1;
        if x < 0 || x >= w || y < 0 || y >= h {
            return None;
        }
        if let Some(id) = collection.at(x as u32, y as u32) {
            return Some(id);
        }
        while n <= max_steps {
            let (stp_y, _) = update_xy(&mut y, &mut x, &mut error, dy, dx);
            n += 1;
            if x < 0 || x >= w || y < 0 || y >= h {
                return None;
            }
            if let Some(id) = collection.at(x as u32, y as u32) {
                return Some(id);
            }
            let ny = y - stp_y;
            if ny < 0 || ny >= h {
                return None;
            }
            if let Some(id) = collection.at(x as u32, ny as u32) {
                return Some(id);
            }
        }
    } else {
        let _ = update_xy(&mut x, &mut y, &mut error, dx, dy);
        n += 1;
        if x < 0 || x >= w || y < 0 || y >= h {
            return None;
        }
        let cur = y as usize * map.width as usize + x as usize;
        let dx2 = map.dx[cur];
        let dy2 = map.dy[cur];
        if dx2 * dx2 + dy2 * dy2 > threshold_squared {
            let flip = sign(dx2 * dx_ref + dy2 * dy_ref);
            if flip != 0 && dx2 != 0.0 {
                dx = flip as f32 * dx2;
                dy = flip as f32 * dy2;
            }
        }
        let _ = update_xy(&mut x, &mut y, &mut error, dx, dy);
        n += 1;
        if x < 0 || x >= w || y < 0 || y >= h {
            return None;
        }
        if let Some(id) = collection.at(x as u32, y as u32) {
            return Some(id);
        }
        while n <= max_steps {
            let (stp_x, _) = update_xy(&mut x, &mut y, &mut error, dx, dy);
            n += 1;
            if x < 0 || x >= w || y < 0 || y >= h {
                return None;
            }
            if let Some(id) = collection.at(x as u32, y as u32) {
                return Some(id);
            }
            let nx = x - stp_x;
            if nx < 0 || nx >= w {
                return None;
            }
            if let Some(id) = collection.at(nx as u32, y as u32) {
                return Some(id);
            }
        }
    }
    None
}

#[inline]
fn distance(collection: &EdgePointCollection, a: EdgeId, b: EdgeId) -> f32 {
    let pa = collection.get(a);
    let pb = collection.get(b);
    (pa.x - pb.x).hypot(pa.y - pb.y)
}

/// Vérifie l'angle entre deux gradients consécutifs (`-g_a . g_b >= threshold * |g_a| * |g_b|`).
fn angle_ok(collection: &EdgePointCollection, a: EdgeId, b: EdgeId, threshold: f32) -> bool {
    let pa: &EdgePoint = collection.get(a);
    let pb = collection.get(b);
    let neg_dot = -(pa.gx * pb.gx + pa.gy * pb.gy);
    if threshold == 0.0 {
        neg_dot >= 0.0
    } else {
        neg_dot >= threshold * pa.magnitude * pb.magnitude
    }
}

/// Vérifie que toutes les distances partielles sont dans un facteur `ratio`.
fn ratio_ok(distances: &[f32], ratio: f32) -> bool {
    distances
        .iter()
        .all(|&a| distances.iter().all(|&b| a <= b * ratio && b <= a * ratio))
}

/// Exécute le vote sur une collection de points de contour.
pub fn vote(collection: &mut EdgePointCollection, map: &EdgeMap, params: &Params) -> VoteResult {
    let n = collection.len();
    // Le seuil C++ s'applique déjà à la magnitude au carré (dx*dx + dy*dy).
    let threshold_squared = params.thr_gradient_mag_in_vote as f32;
    let max_dist = params.dist_search;
    let parallel = params.use_parallel();
    #[cfg(not(feature = "parallel"))]
    let _ = parallel;

    let (before, after): (Vec<Option<EdgeId>>, Vec<Option<EdgeId>>) = {
        #[cfg(feature = "parallel")]
        if parallel {
            use rayon::prelude::*;
            (0..n)
                .into_par_iter()
                .map(|id| {
                    let b = field_descent(
                        collection,
                        map,
                        id as EdgeId,
                        -1,
                        max_dist,
                        threshold_squared,
                    );
                    let a = field_descent(
                        collection,
                        map,
                        id as EdgeId,
                        1,
                        max_dist,
                        threshold_squared,
                    );
                    (b, a)
                })
                .unzip()
        } else {
            let mut b_vec = vec![None; n];
            let mut a_vec = vec![None; n];
            for id in 0..n {
                b_vec[id] = field_descent(
                    collection,
                    map,
                    id as EdgeId,
                    -1,
                    max_dist,
                    threshold_squared,
                );
                a_vec[id] = field_descent(
                    collection,
                    map,
                    id as EdgeId,
                    1,
                    max_dist,
                    threshold_squared,
                );
            }
            (b_vec, a_vec)
        }
        #[cfg(not(feature = "parallel"))]
        {
            let mut b_vec = vec![None; n];
            let mut a_vec = vec![None; n];
            for id in 0..n {
                b_vec[id] = field_descent(
                    collection,
                    map,
                    id as EdgeId,
                    -1,
                    max_dist,
                    threshold_squared,
                );
                a_vec[id] = field_descent(
                    collection,
                    map,
                    id as EdgeId,
                    1,
                    max_dist,
                    threshold_squared,
                );
            }
            (b_vec, a_vec)
        }
    };

    let vote_for_point = |id: usize| -> Option<(EdgeId, f32)> {
        let mut current = match before[id] {
            Some(c) if angle_ok(collection, id as EdgeId, c, params.angle_voting) => c,
            _ => return None,
        };
        let mut distances = Vec::with_capacity(params.n_crowns * 2 - 1);
        let d0 = distance(collection, id as EdgeId, current);
        distances.push(d0);
        let mut total = d0;
        let mut chosen = None;

        for _ in 1..params.n_crowns {
            chosen = None;
            // Saut vers l'extérieur.
            let target = after[current as usize]?;
            if !angle_ok(collection, current, target, params.angle_voting) {
                break;
            }
            let d = distance(collection, target, current);
            distances.push(d);
            total += d;
            if !ratio_ok(&distances, params.ratio_voting) {
                break;
            }
            current = target;

            // Retour vers l'intérieur.
            let target = before[current as usize]?;
            if !angle_ok(collection, current, target, params.angle_voting) {
                break;
            }
            let d = distance(collection, target, current);
            distances.push(d);
            total += d;
            if !ratio_ok(&distances, params.ratio_voting) {
                break;
            }
            current = target;
            chosen = Some(current);
        }

        chosen.map(|chosen_id| (chosen_id, total))
    };

    let votes_per_point: Vec<Option<(EdgeId, f32)>> = {
        #[cfg(feature = "parallel")]
        if parallel {
            use rayon::prelude::*;
            (0..n).into_par_iter().map(vote_for_point).collect()
        } else {
            (0..n).map(vote_for_point).collect()
        }
        #[cfg(not(feature = "parallel"))]
        {
            (0..n).map(vote_for_point).collect()
        }
    };

    // Réduction séquentielle dans l'ordre exact 0..n : préserve l'ordre de `voters`,
    // l'accumulation flottante de `flow_length` et l'ordre des `seeds`.
    let mut voters = vec![Vec::<EdgeId>::new(); n];
    let mut seeds = Vec::new();
    for (id, vote_opt) in votes_per_point.into_iter().enumerate() {
        if let Some((chosen_id, total)) = vote_opt {
            let index = chosen_id as usize;
            voters[index].push(id as EdgeId);
            let count = voters[index].len();
            let point = collection.get_mut(chosen_id);
            point.flow_length = (point.flow_length * (count - 1) as f32 + total) / count as f32;
            if count >= params.min_votes_to_select_candidate {
                if point.votes == 0 {
                    seeds.push(chosen_id);
                }
                point.votes = count as u32;
            }
        }
    }

    // Ordre déterministe : votes décroissants, en préservant l'ordre de parcours en cas d'égalité.
    seeds.sort_by_key(|&a| std::cmp::Reverse(collection.get(a).votes));

    VoteResult {
        seeds,
        voters,
        before,
        after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RADII: [f32; 6] = [6.0, 9.0, 12.0, 15.0, 18.0, 21.0];

    /// Anneaux concentriques synthétiques avec gradients alternés (comme des
    /// couronnes noires/blanches) et carte de gradient complète.
    fn concentric() -> (EdgePointCollection, EdgeMap) {
        let (width, height) = (128u32, 128u32);
        let n = width as usize * height as usize;
        let mut dx = vec![0.0f32; n];
        let mut dy = vec![0.0f32; n];
        let mut magnitude = vec![0.0f32; n];

        for y in 0..height {
            for x in 0..width {
                let rx = x as f32 - 64.0;
                let ry = y as f32 - 64.0;
                let r = rx.hypot(ry);
                if r < 1.0 {
                    continue;
                }
                let ring = RADII
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| (r - **a).abs().total_cmp(&(r - **b).abs()))
                    .unwrap()
                    .0;
                let sign = if (5 - ring) % 2 == 0 { 1.0 } else { -1.0 };
                let i = y as usize * width as usize + x as usize;
                dx[i] = sign * 255.0 * rx / r;
                dy[i] = sign * 255.0 * ry / r;
                magnitude[i] = 255.0;
            }
        }

        let mut points = Vec::new();
        for &r in &RADII {
            let count = (TAU * r) as usize;
            for k in 0..count {
                let t = k as f32 * TAU / count as f32;
                let x = (64.0 + r * t.cos()).round() as u32;
                let y = (64.0 + r * t.sin()).round() as u32;
                let i = y as usize * width as usize + x as usize;
                points.push(EdgePoint::new(x as f32, y as f32, dx[i], dy[i]));
            }
        }
        let collection = EdgePointCollection::from_points(width, height, points);
        let map = EdgeMap {
            width,
            height,
            strong: vec![false; n],
            weak: vec![false; n],
            dx,
            dy,
            magnitude,
        };
        (collection, map)
    }

    #[test]
    fn finds_seeds_on_concentric_rings() {
        let (mut collection, map) = concentric();
        let result = vote(&mut collection, &map, &Params::default());
        assert!(!result.seeds.is_empty(), "aucun seed trouvé");
        assert!(result.seeds.iter().all(|&id| collection.get(id).votes >= 3));
        assert!(result.seeds.iter().all(|&id| {
            let p = collection.get(id);
            (p.x - 64.0).hypot(p.y - 64.0) < 22.0
        }));
    }

    #[test]
    fn deterministic_order() {
        let params = Params::default();
        let (mut a, map_a) = concentric();
        let (mut b, map_b) = concentric();
        assert_eq!(
            vote(&mut a, &map_a, &params).seeds,
            vote(&mut b, &map_b, &params).seeds
        );
    }

    #[test]
    fn empty_collection_has_no_seeds() {
        let map = EdgeMap {
            width: 8,
            height: 8,
            strong: vec![false; 64],
            weak: vec![false; 64],
            dx: vec![0.0; 64],
            dy: vec![0.0; 64],
            magnitude: vec![0.0; 64],
        };
        let mut collection = EdgePointCollection::from_points(8, 8, Vec::new());
        let result = vote(&mut collection, &map, &Params::default());
        assert!(result.seeds.is_empty());
    }

    #[test]
    fn seeds_are_deduplicated_and_partial_chains_rejected() {
        let (mut collection, map) = concentric();
        let result = vote(&mut collection, &map, &Params::default());
        let mut unique = result.seeds.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), result.seeds.len(), "seeds dupliqués");

        // Avec n_crowns = 4 sur une cible à 3 couronnes (6 anneaux), aucune
        // chaîne complète de 7 sauts n'existe : aucun vote ne doit être émis.
        let params4 = Params {
            n_crowns: 4,
            ..Params::default()
        };
        let (mut col4, map4) = concentric();
        let res4 = vote(&mut col4, &map4, &params4);
        assert!(res4.seeds.is_empty(), "chaînes partielles acceptées à tort");
    }

    fn blank_map(width: u32, height: u32) -> EdgeMap {
        let n = width as usize * height as usize;
        EdgeMap {
            width,
            height,
            strong: vec![false; n],
            weak: vec![false; n],
            dx: vec![0.0; n],
            dy: vec![0.0; n],
            magnitude: vec![0.0; n],
        }
    }

    #[test]
    fn field_descent_reads_new_pixel_gradient_x_major() {
        let mut map = blank_map(16, 16);
        let w = map.width as usize;
        // Start at (4, 4) with horizontal gradient (10, 0) -> first step reaches (5, 4).
        map.dx[4 * w + 4] = 10.0;
        map.dy[4 * w + 4] = 0.0;
        // At (5, 4), gradient turns 45° diagonal (10, 10) -> ray reaches (8, 7).
        map.dx[4 * w + 5] = 10.0;
        map.dy[4 * w + 5] = 10.0;
        let collection = EdgePointCollection::from_points(
            16,
            16,
            vec![
                EdgePoint::new(4.0, 4.0, 10.0, 0.0),
                EdgePoint::new(8.0, 7.0, -10.0, -10.0),
            ],
        );
        assert_eq!(field_descent(&collection, &map, 0, 1, 10, 10.0), Some(1));
    }

    #[test]
    fn field_descent_reads_new_pixel_gradient_y_major() {
        let mut map = blank_map(16, 16);
        let w = map.width as usize;
        // Start at (4, 4) with vertical gradient (0, 10) -> first step reaches (4, 5).
        map.dx[4 * w + 4] = 0.0;
        map.dy[4 * w + 4] = 10.0;
        // At (4, 5), gradient turns 45° diagonal (10, 10) -> ray reaches (7, 8).
        map.dx[5 * w + 4] = 10.0;
        map.dy[5 * w + 4] = 10.0;
        let collection = EdgePointCollection::from_points(
            16,
            16,
            vec![
                EdgePoint::new(4.0, 4.0, 0.0, 10.0),
                EdgePoint::new(7.0, 8.0, -10.0, -10.0),
            ],
        );
        assert_eq!(field_descent(&collection, &map, 0, 1, 10, 10.0), Some(1));
    }

    #[test]
    fn field_descent_ignores_orthogonal_new_gradient_and_checks_bounds() {
        let mut map = blank_map(16, 16);
        let w = map.width as usize;
        // Start at (4, 4) with (10, 0); at (5, 4) gradient is orthogonal (0, 10) => flip == 0.
        map.dx[4 * w + 4] = 10.0;
        map.dy[4 * w + 4] = 0.0;
        map.dx[4 * w + 5] = 0.0;
        map.dy[4 * w + 5] = 10.0;
        // Start at border (0, 4) with (-10, 0) => first step (-1, 4) is out of bounds.
        map.dx[4 * w] = -10.0;
        map.dy[4 * w] = 0.0;
        let collection = EdgePointCollection::from_points(
            16,
            16,
            vec![
                EdgePoint::new(4.0, 4.0, 10.0, 0.0),
                EdgePoint::new(7.0, 4.0, -10.0, 0.0),
                EdgePoint::new(0.0, 4.0, -10.0, 0.0),
            ],
        );
        assert_eq!(field_descent(&collection, &map, 0, 1, 10, 10.0), Some(1));
        assert_eq!(field_descent(&collection, &map, 2, 1, 10, 10.0), None);
    }

    #[test]
    fn angle_ok_scales_nonzero_threshold_by_magnitudes() {
        let collection = EdgePointCollection::from_points(
            8,
            8,
            vec![
                EdgePoint::new(0.0, 0.0, 100.0, 0.0),
                EdgePoint::new(1.0, 0.0, -10.0, 99.5), // cos ≈ 0.1
                EdgePoint::new(2.0, 0.0, -100.0, 0.0), // cos = 1.0
                EdgePoint::new(3.0, 0.0, 1.0, 100.0),  // cos < 0
            ],
        );
        assert!(!angle_ok(&collection, 0, 1, 0.5));
        assert!(angle_ok(&collection, 0, 2, 0.5));
        assert!(angle_ok(&collection, 0, 1, 0.0));
        assert!(!angle_ok(&collection, 0, 3, 0.0));
    }
}
