//! Ajustement d'ellipse (Fitzgibbon/Halir-Flusser), cercle, LMeDs et `Pcg32` (S4).
//!
//! Port fidèle de `Fitting.cpp`, `Vote.cpp::outlierRemoval` et `Statistic.cpp`.

use std::f32::consts::PI;

use nalgebra::{DMatrix, Matrix3, Matrix5, Vector3, Vector5};

use crate::error::{CctagError, Result};
use crate::geom::{EdgeId, Ellipse, Point2};
use crate::imaging::EdgePointCollection;

/// Générateur `pcg32` (`pcg_engines::setseq_xsh_rr_64_32`), sans état global (ADR-0005).
#[derive(Clone, Debug)]
pub struct Pcg32 {
    state: u64,
}

impl Pcg32 {
    const MULT: u64 = 6_364_136_223_846_793_005;
    const INC: u64 = 1_442_695_040_888_963_407;

    /// Initializes a new `Pcg32` generator from `seed`.
    pub fn new(seed: u64) -> Self {
        let state = seed
            .wrapping_add(Self::INC)
            .wrapping_mul(Self::MULT)
            .wrapping_add(Self::INC);
        Self { state }
    }

    /// Generates the next uniformly distributed `u32`.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(Self::MULT).wrapping_add(Self::INC);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Generates a uniformly distributed integer in `0..upper_bound.max(1)`.
    #[inline]
    pub fn bounded(&mut self, upper_bound: u32) -> u32 {
        let bound = upper_bound.max(1);
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let r = self.next_u32();
            if r >= threshold {
                return r % bound;
            }
        }
    }

    /// Port exact de `rand_5_k` (`Statistic.cpp:16-29`).
    pub fn rand_5_k(&mut self, n: usize) -> [usize; 5] {
        let mut perm = [0usize; 5];
        for i in 0..5 {
            loop {
                let r = self.bounded(n as u32) as usize;
                if !perm[..i].contains(&r) {
                    perm[i] = r;
                    break;
                }
            }
        }
        perm
    }
}

/// Médiane standard (`computeMedian` de `Identification.hpp`).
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

/// Médiane `medianRef` de `Statistic.hpp:141` (`v[v.len() / 2]`).
pub fn median_ref(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    values[values.len() / 2]
}

/// Vecteurs propres réels unitaires d'une matrice 3x3 réelle.
fn real_eigenvectors_3x3(m: &Matrix3<f32>) -> Vec<Vector3<f32>> {
    let a00 = m[(0, 0)] as f64;
    let a01 = m[(0, 1)] as f64;
    let a02 = m[(0, 2)] as f64;
    let a10 = m[(1, 0)] as f64;
    let a11 = m[(1, 1)] as f64;
    let a12 = m[(1, 2)] as f64;
    let a20 = m[(2, 0)] as f64;
    let a21 = m[(2, 1)] as f64;
    let a22 = m[(2, 2)] as f64;

    let tr = a00 + a11 + a22;
    let c1 = (a00 * a11 - a01 * a10) + (a00 * a22 - a02 * a20) + (a11 * a22 - a12 * a21);
    let det = a00 * (a11 * a22 - a12 * a21) - a01 * (a10 * a22 - a12 * a20)
        + a02 * (a10 * a21 - a11 * a20);

    let p = c1 - tr * tr / 3.0;
    let q = -det + tr * c1 / 3.0 - 2.0 * tr * tr * tr / 27.0;
    let disc = (q * q) / 4.0 + (p * p * p) / 27.0;

    let mut roots = Vec::with_capacity(3);
    if disc <= 1e-14 {
        let r = (-p / 3.0).max(0.0).sqrt();
        let phi = if r > 0.0 {
            (-q / (2.0 * r * r * r)).clamp(-1.0, 1.0).acos() / 3.0
        } else {
            0.0
        };
        let pi23 = 2.0 * std::f64::consts::PI / 3.0;
        roots.push(2.0 * r * phi.cos() + tr / 3.0);
        roots.push(2.0 * r * (phi + pi23).cos() + tr / 3.0);
        roots.push(2.0 * r * (phi + 2.0 * pi23).cos() + tr / 3.0);
    } else {
        let s = disc.sqrt();
        let u = (-q / 2.0 + s).cbrt();
        let v = (-q / 2.0 - s).cbrt();
        roots.push(u + v + tr / 3.0);
    }

    let mut vecs = Vec::with_capacity(roots.len());
    for mut lam in roots {
        for _ in 0..4 {
            let f = lam * lam * lam - tr * lam * lam + c1 * lam - det;
            let df = 3.0 * lam * lam - 2.0 * tr * lam + c1;
            if df.abs() > 1e-24 {
                lam -= f / df;
            }
        }
        let b = [
            [a00 - lam, a01, a02],
            [a10, a11 - lam, a12],
            [a20, a21, a22 - lam],
        ];
        let mut best_n2 = -1.0f64;
        let (mut vx, mut vy, mut vz) = (0.0, 0.0, 0.0);
        for r1 in 0..3 {
            let r2 = (r1 + 1) % 3;
            let cx = b[r1][1] * b[r2][2] - b[r1][2] * b[r2][1];
            let cy = b[r1][2] * b[r2][0] - b[r1][0] * b[r2][2];
            let cz = b[r1][0] * b[r2][1] - b[r1][1] * b[r2][0];
            let n2 = cx * cx + cy * cy + cz * cz;
            if n2 > best_n2 {
                best_n2 = n2;
                vx = cx;
                vy = cy;
                vz = cz;
            }
        }
        if best_n2 > 1e-30 {
            let n = best_n2.sqrt();
            vecs.push(Vector3::new(
                (vx / n) as f32,
                (vy / n) as f32,
                (vz / n) as f32,
            ));
        }
    }
    vecs
}

/// Valeurs propres symétriques 2x2 (`val0 >= val1`, vecteur propre associé à `val1`).
fn svd_2x2_sym(s00: f32, s01: f32, s11: f32) -> (f32, f32, f32, f32) {
    let trace = (s00 + s11) as f64;
    let diff = (s00 - s11) as f64;
    let disc = (diff * diff + 4.0 * (s01 as f64) * (s01 as f64)).sqrt();
    let l1 = 0.5 * (trace + disc);
    let l2 = 0.5 * (trace - disc);
    let theta = 0.5 * (2.0 * s01 as f64).atan2(s00 as f64 - s11 as f64);
    let (c, s) = (theta.cos(), theta.sin());
    (l1 as f32, l2 as f32, (-s) as f32, c as f32)
}

/// Ajustement direct de Fitzgibbon/Halir-Flusser (`Fitting.cpp:88-204`).
pub fn fit_ellipse_points(points: &[Point2]) -> Result<Ellipse> {
    if points.len() < 5 {
        return Err(CctagError::EllipseFitting("moins de 5 points".into()));
    }
    let n = points.len() as f32;
    let (mut ox, mut oy) = (0.0f32, 0.0f32);
    for p in points {
        ox += p.x;
        oy += p.y;
    }
    ox /= n;
    oy /= n;

    let mut s1 = Matrix3::<f32>::zeros();
    let mut s2 = Matrix3::<f32>::zeros();
    let mut s3 = Matrix3::<f32>::zeros();
    for p in points {
        let x = p.x - ox;
        let y = p.y - oy;
        let d1 = [x * x, x * y, y * y];
        let d2 = [x, y, 1.0];
        for r in 0..3 {
            for c in 0..3 {
                s1[(r, c)] += d1[r] * d1[c];
                s2[(r, c)] += d1[r] * d2[c];
                s3[(r, c)] += d2[r] * d2[c];
            }
        }
    }
    let s3_inv = s3
        .try_inverse()
        .ok_or_else(|| CctagError::EllipseFitting("points colinéaires".into()))?;
    let t = -s3_inv * s2.transpose();
    let c1_inv = Matrix3::new(0.0, 0.0, 0.5, 0.0, -1.0, 0.0, 0.5, 0.0, 0.0);
    let m = c1_inv * (s1 + s2 * t);

    let evs = real_eigenvectors_3x3(&m);
    let mut min_val = f32::MAX;
    let mut best = None;
    for ev in &evs {
        let cond = 4.0 * ev[0] * ev[2] - ev[1] * ev[1];
        if cond > f32::EPSILON && cond < min_val {
            min_val = cond;
            best = Some(*ev);
        }
    }
    let a1 = best.ok_or_else(|| CctagError::EllipseFitting("conique dégénérée".into()))?;
    let a2 = t * a1;
    let mut coef = [a1[0], a1[1], a1[2], a2[0], a2[1], a2[2]];

    let mut idet = coef[0] * coef[2] - coef[1] * coef[1] / 4.0;
    idet = if idet > f32::EPSILON { 1.0 / idet } else { 0.0 };
    let scale = (idet / 4.0).sqrt();
    if !scale.is_finite() || scale < f32::EPSILON {
        return Err(CctagError::EllipseFitting("singularité 1".into()));
    }
    for c in &mut coef {
        *c *= scale;
    }
    let (aa, bb, cc, dd, ee, mut ff) = (coef[0], coef[1], coef[2], coef[3], coef[4], coef[5]);
    let cx = (-dd * cc + ee * bb / 2.0) * 2.0;
    let cy = (-aa * ee + dd * bb / 2.0) * 2.0;
    ff += aa * cx * cx + bb * cx * cy + cc * cy * cy + dd * cx + ee * cy;
    if !ff.is_finite() || ff.abs() < f32::EPSILON {
        return Err(CctagError::EllipseFitting("singularité 2".into()));
    }

    let (val0, val1, u01, u11) = svd_2x2_sym(aa / -ff, (bb / 2.0) / -ff, cc / -ff);
    if !val0.is_finite() || !val1.is_finite() || val0 <= 0.0 || val1 <= 0.0 {
        return Err(CctagError::EllipseFitting(
            "ellipse dégénérée ou imaginaire".into(),
        ));
    }
    let r0 = (1.0 / val0).sqrt();
    let r1 = (1.0 / val1).sqrt();
    let angle = PI - u01.atan2(u11);
    Ellipse::new(Point2::new(cx + ox, cy + oy), r0, r1, angle)
}

/// Ajuste une ellipse aux points de la collection par Fitzgibbon.
pub fn fit_ellipse(collection: &EdgePointCollection, ids: &[EdgeId]) -> Result<Ellipse> {
    let pts: Vec<Point2> = ids
        .iter()
        .map(|&id| {
            let p = collection.get(id);
            Point2::new(p.x, p.y)
        })
        .collect();
    fit_ellipse_points(&pts)
}

/// Ajuste un cercle aux points (secours quand l'arc est trop court).
pub fn fit_circle(collection: &EdgePointCollection, ids: &[EdgeId]) -> Result<Ellipse> {
    if ids.len() < 3 {
        return Err(CctagError::EllipseFitting(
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
        .ok_or_else(|| CctagError::EllipseFitting("SVD cercle échouée".into()))?;
    let v = v_t.transpose();
    if v.ncols() < 4 {
        return Err(CctagError::EllipseFitting("SVD cercle dégénérée".into()));
    }
    let divisor = v[(3, 3)];
    if divisor.abs() <= f32::EPSILON {
        return Err(CctagError::EllipseFitting("cercle dégénéré".into()));
    }
    let center_x = -0.5 * v[(0, 3)] / divisor;
    let center_y = -0.5 * v[(1, 3)] / divisor;
    let radius_squared = center_x * center_x + center_y * center_y - v[(2, 3)] / divisor;
    if !radius_squared.is_finite() || radius_squared <= 0.0 {
        return Err(CctagError::EllipseFitting(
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

/// Port de `innerProdMin` / `isGoodEGPoints`.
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
    }
    min <= THR_COS_DIFF_MAX
}

/// Élimination d'outliers LMeDs (`Vote.cpp:413-575`) avec `Pcg32` local.
pub fn robust_outlier_removal_with_rng(
    collection: &EdgePointCollection,
    ids: &[EdgeId],
    threshold: f32,
    weighted: bool,
    max_size: usize,
    rng: &mut Pcg32,
) -> (Vec<EdgeId>, f32) {
    let empty = (Vec::new(), f32::INFINITY);
    let n_sub = ids.len().min(max_size);
    if n_sub < 5 {
        return empty;
    }
    let step = ids.len() as f32 / n_sub as f32;
    let mut subsampled = Vec::with_capacity(n_sub);
    let mut k = 0usize;
    for (i_ep, &id) in ids.iter().enumerate() {
        if i_ep == (k as f32 * step) as usize {
            k += 1;
            subsampled.push(id);
        }
    }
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

    let mut best_median = 10_000_000.0f32;
    let mut best_ellipse: Option<Ellipse> = None;
    let mut counter = 0usize;
    let mut total_iters = 0usize;
    while counter < 70 && total_iters < 10_000 {
        total_iters += 1;
        let perm = rng.rand_5_k(samples.len());
        let mut a = Matrix5::<f32>::zeros();
        let mut b = Vector5::<f32>::zeros();
        for row in 0..5 {
            let p = samples[perm[row]];
            a[(row, 0)] = p.x * p.x;
            a[(row, 1)] = 2.0 * p.x * p.y;
            a[(row, 2)] = p.y * p.y;
            a[(row, 3)] = 2.0 * p.x;
            a[(row, 4)] = 2.0 * p.y;
            b[row] = -1.0;
        }
        if a.determinant() != 0.0 {
            if let Some(solution) = a.lu().solve(&b) {
                if solution[0] * solution[2] - solution[1] * solution[1] > 0.0 {
                    let conic = Matrix3::new(
                        solution[0],
                        solution[1],
                        solution[3],
                        solution[1],
                        solution[2],
                        solution[4],
                        solution[3],
                        solution[4],
                        1.0,
                    );
                    let Ok(ellipse) = Ellipse::from_conic(&conic) else {
                        // Vote.cpp:504-537 : le catch(...) n'incrémente pas counter.
                        continue;
                    };
                    let ratio = ellipse.a / ellipse.b;
                    if (0.04..=25.0).contains(&ratio) {
                        let mut distances: Vec<f32> = samples
                            .iter()
                            .zip(&weights)
                            .map(|(p, weight)| ellipse.polar_distance(*p) * weight)
                            .collect();
                        let sm = median_ref(&mut distances);
                        if sm < best_median {
                            best_median = sm;
                            best_ellipse = Some(ellipse);
                            counter = 0;
                            continue;
                        }
                    }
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
        if distance <= threshold * best_median.max(f32::EPSILON) {
            kept.push(id);
            final_distances.push(distance);
        }
    }
    if final_distances.is_empty() {
        return empty;
    }
    (kept, median_ref(&mut final_distances))
}

/// Wrapper avec graine locale explicite (pour tests et appels isolés).
#[cfg(test)]
pub fn robust_outlier_removal(
    collection: &EdgePointCollection,
    ids: &[EdgeId],
    threshold: f32,
    weighted: bool,
    max_size: usize,
    seed: u64,
) -> (Vec<EdgeId>, f32) {
    let mut rng = Pcg32::new(seed);
    robust_outlier_removal_with_rng(collection, ids, threshold, weighted, max_size, &mut rng)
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
        assert!((fitted.center.x - 50.0).abs() < 1e-2);
        assert!((fitted.center.y - 40.0).abs() < 1e-2);
        assert!((fitted.a - 20.0).abs() < 1e-2);
        assert!((fitted.b - 8.0).abs() < 1e-2);
    }

    #[test]
    fn lmeds_removes_outliers() {
        let center = Point2::new(40.0, 30.0);
        let mut points: Vec<Point2> = ellipse_points(center, 12.0, 8.0, 0.2)
            .into_iter()
            .map(|p| Point2::new(p.x.round(), p.y.round()))
            .collect();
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
        let (kept, sm) = robust_outlier_removal(&collection, &ids, 30.0, false, 60, 271_828);
        assert!(sm.is_finite());
        assert!(kept.len() >= 100);
        assert!(kept.len() < ids.len());
    }

    #[test]
    fn median_is_deterministic() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
    }

    #[test]
    fn pcg32_is_deterministic_and_unique() {
        let mut a = Pcg32::new(271_828);
        let mut b = Pcg32::new(271_828);
        assert_eq!(a.next_u32(), b.next_u32());
        let perm = a.rand_5_k(20);
        let mut sorted = perm;
        sorted.sort_unstable();
        assert!(sorted.windows(2).all(|w| w[0] < w[1]));
        assert!(sorted.iter().all(|&x| x < 20));
    }

    #[test]
    fn svd_2x2_sym_does_not_mask_negative_eigenvalues() {
        let (v0, v1, _, _) = svd_2x2_sym(-1.0, 0.0, -2.0);
        assert!(
            v0 <= 0.0 && v1 <= 0.0,
            "negative eigenvalues masked: ({v0}, {v1})"
        );
        let (h0, h1, _, _) = svd_2x2_sym(1.0, 0.0, -2.0);
        assert!(
            h0 > 0.0 && h1 < 0.0,
            "indefinite eigenvalues masked: ({h0}, {h1})"
        );
    }

    #[test]
    fn lmeds_keeps_points_on_perfect_ellipse() {
        let coords = [
            (60.0, 50.0),
            (40.0, 50.0),
            (50.0, 60.0),
            (50.0, 40.0),
            (56.0, 58.0),
            (58.0, 56.0),
            (44.0, 58.0),
            (42.0, 56.0),
            (56.0, 42.0),
            (58.0, 44.0),
            (44.0, 42.0),
            (42.0, 44.0),
        ];
        let ids: Vec<EdgeId> = (0..coords.len() as EdgeId).collect();
        let collection = EdgePointCollection::from_points(
            80,
            80,
            coords
                .iter()
                .map(|&(x, y)| crate::geom::EdgePoint::new(x, y, x - 50.0, y - 50.0))
                .collect(),
        );
        let (kept, sm) = robust_outlier_removal(&collection, &ids, 3.0, false, 60, 271_828);
        assert_eq!(
            kept.len(),
            coords.len(),
            "perfect ellipse points were rejected"
        );
        assert!(sm.is_finite());
    }
}
