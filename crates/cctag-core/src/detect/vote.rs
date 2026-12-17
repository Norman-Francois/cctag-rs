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
fn update_xy(x: &mut i32, y: &mut i32, error: &mut f32, dx: f32, dy: f32) -> (i32, i32) {
    let step_x = sign(dx);
    let step_y = sign(dy);
    if dy.abs() > dx.abs() {
        *error += (dx / dy).abs();
        *y += step_y;
        if *error >= 0.5 {
            *x += step_x;
            *error -= 1.0;
        }
    } else {
        *error += (dy / dx).abs();
        *x += step_x;
        if *error >= 0.5 {
            *y += step_y;
            *error -= 1.0;
        }
    }
    (step_x, step_y)
}

/// Descente de champ fidèle à `gradientDirectionDescent`.
///
/// On suit le gradient avec une marche de Bresenham, en inversant son sens
/// quand le champ s'oppose à la direction de référence (anneaux alternés).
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
    let index = |x: i32, y: i32| -> Option<usize> {
        if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
            return None;
        }
        Some(y as usize * map.width as usize + x as usize)
    };
    let original = index(px, py)?;
    let mut dx = dir as f32 * map.dx[original];
    let mut dy = dir as f32 * map.dy[original];
    if dx * dx + dy * dy <= threshold_squared {
        return None;
    }
    let (dx_ref, dy_ref) = (dx, dy);
    let (mut x, mut y) = (px, py);
    let mut error = 0.0f32;

    // Deux premiers pas, puis contrôle de cohérence du champ (C++).
    for _ in 0..2 {
        let _ = update_xy(&mut x, &mut y, &mut error, dx, dy);
        if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
            return None;
        }
        if let Some(id) = collection.at(x as u32, y as u32) {
            if id != start {
                return Some(id);
            }
        }
        if dx * dx + dy * dy > threshold_squared {
            let gx = map.dx[original];
            let gy = map.dy[original];
            let flip = sign(gx * dx_ref + gy * dy_ref);
            dx = flip as f32 * gx;
            dy = flip as f32 * gy;
        }
    }

    for _ in 0..max_steps {
        let (step_x, step_y) = update_xy(&mut x, &mut y, &mut error, dx, dy);
        if x < 0 || y < 0 || x >= map.width as i32 || y >= map.height as i32 {
            return None;
        }
        if let Some(id) = collection.at(x as u32, y as u32) {
            if id != start {
                return Some(id);
            }
        }
        // Voisin de repli sur l'axe dominant, comme dans le C++.
        let (nx, ny) = if dy.abs() > dx.abs() {
            (x, y - step_y)
        } else {
            (x - step_x, y)
        };
        if nx >= 0 && ny >= 0 {
            if let Some(id) = collection.at(nx as u32, ny as u32) {
                if id != start {
                    return Some(id);
                }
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

/// Vérifie l'angle entre deux gradients consécutifs (seuil 0 par défaut).
fn angle_ok(collection: &EdgePointCollection, a: EdgeId, b: EdgeId, threshold: f32) -> bool {
    let pa: &EdgePoint = collection.get(a);
    let pb = collection.get(b);
    if pa.magnitude <= 0.0 || pb.magnitude <= 0.0 {
        return false;
    }
    // Test strict de CCTag : les gradients consécutifs sur une ligne de champ
    // sont opposés (couronnes noires/blanches alternées). ADR-0016.
    let cos = -(pa.gx * pb.gx + pa.gy * pb.gy) / (pa.magnitude * pb.magnitude);
    cos >= threshold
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

    let mut before = vec![None; n];
    let mut after = vec![None; n];
    for id in 0..n {
        before[id] = field_descent(
            collection,
            map,
            id as EdgeId,
            -1,
            max_dist,
            threshold_squared,
        );
        after[id] = field_descent(
            collection,
            map,
            id as EdgeId,
            1,
            max_dist,
            threshold_squared,
        );
    }

    let mut voters = vec![Vec::<EdgeId>::new(); n];
    let mut seeds = Vec::new();

    for id in 0..n {
        let mut current = match before[id] {
            Some(c) => c,
            None => continue,
        };
        let mut distances = vec![distance(collection, id as EdgeId, current)];
        let mut total = distances[0];
        let mut chosen = None;

        for _ in 1..params.n_crowns {
            // Saut vers l'extérieur.
            let target = match after[current as usize] {
                Some(t) => t,
                None => break,
            };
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
            let target = match before[current as usize] {
                Some(t) => t,
                None => break,
            };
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

        if let Some(chosen_id) = chosen {
            let index = chosen_id as usize;
            voters[index].push(id as EdgeId);
            let count = voters[index].len() as f32;
            let point = collection.get_mut(chosen_id);
            point.flow_length = (point.flow_length * (count - 1.0) + total) / count;
            point.votes = count as u32;
            if count >= params.min_votes_to_select_candidate as f32 {
                seeds.push(chosen_id);
            }
        }
    }

    // Ordre déterministe : votes décroissants, puis identifiant croissant (ADR-0005).
    seeds.sort_by(|&a, &b| {
        collection
            .get(b)
            .votes
            .cmp(&collection.get(a).votes)
            .then(a.cmp(&b))
    });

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
                let sign = if ring % 2 == 0 { 1.0 } else { -1.0 };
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
}
