//! Représentation géométrique des ellipses (`a >= b > 0`, `angle ∈ (-π/2, π/2]`, ADR-0007).
//!
//! Contrairement à l'implémentation C++ qui stocke simultanément les paramètres et la matrice
//! conique (en utilisant souvent l'axe `y` comme axe majeur `b >= a`), `cctag-core` stocke
//! uniquement `(center, a, b, angle)` comme source de vérité et calcule la conique à la demande.
//!
//! # Exemple
//!
//! ```rust
//! use cctag_core::{Ellipse, Point2};
//!
//! // Même si l'utilisateur passe a < b, Ellipse::new normalise a >= b et décale l'angle de π/2.
//! let e = Ellipse::new(Point2::new(100.0, 200.0), 10.0, 25.0, 0.0)?;
//! assert_eq!(e.a, 25.0);
//! assert_eq!(e.b, 10.0);
//! assert!(e.is_in_ellipse(Point2::new(100.0, 220.0)));
//! # Ok::<(), cctag_core::CctagError>(())
//! ```

use std::f32::consts::{FRAC_PI_2, PI};

use nalgebra::Matrix3;
#[cfg(feature = "serde")]
use serde::Serialize;

use super::Point2;
use crate::error::{CctagError, Result};

const EPS: f32 = 1e-6;

/// Ellipse définie par son centre, ses demi-axes et son angle.
///
/// Invariants garantis par `new` : `a >= b > 0` et `angle` dans `(-pi/2, pi/2]`.
/// La conique 3x3 est un accesseur dérivé, jamais stockée.
#[derive(Copy, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Ellipse {
    pub center: Point2,
    /// Demi-axe majeur.
    pub a: f32,
    /// Demi-axe mineur.
    pub b: f32,
    /// Angle du demi-axe majeur, en radians.
    pub angle: f32,
}

fn normalize_angle(mut angle: f32) -> f32 {
    while angle > FRAC_PI_2 {
        angle -= PI;
    }
    while angle <= -FRAC_PI_2 {
        angle += PI;
    }
    angle
}

impl Ellipse {
    /// Construit une ellipse en garantissant les invariants.
    pub fn new(center: Point2, a: f32, b: f32, angle: f32) -> Result<Self> {
        if !center.x.is_finite()
            || !center.y.is_finite()
            || !a.is_finite()
            || !b.is_finite()
            || !angle.is_finite()
        {
            return Err(CctagError::EllipseFitting(
                "paramètre d'ellipse non fini".into(),
            ));
        }
        let (mut a, mut b) = (a.abs(), b.abs());
        if a < EPS || b < EPS {
            return Err(CctagError::EllipseFitting("demi-axe dégénéré".into()));
        }
        let mut angle = angle;
        if a < b {
            std::mem::swap(&mut a, &mut b);
            angle += FRAC_PI_2;
        }
        Ok(Self {
            center,
            a,
            b,
            angle: normalize_angle(angle),
        })
    }

    /// Cercle de centre `center` et de rayon `radius`.
    #[inline]
    pub fn circle(center: Point2, radius: f32) -> Result<Self> {
        Self::new(center, radius, radius, 0.0)
    }

    /// Matrice conique 3x3 telle que `x^T C x = 0` sur le contour.
    pub fn conic(&self) -> Matrix3<f32> {
        let ct = self.angle.cos();
        let st = self.angle.sin();
        let l1 = 1.0 / (self.a * self.a);
        let l2 = 1.0 / (self.b * self.b);

        let q11 = ct * ct * l1 + st * st * l2;
        let q12 = ct * st * (l1 - l2);
        let q22 = st * st * l1 + ct * ct * l2;

        let (cx, cy) = (self.center.x, self.center.y);
        let px = q11 * cx + q12 * cy;
        let py = q12 * cx + q22 * cy;
        let k = cx * px + cy * py - 1.0;

        Matrix3::new(q11, q12, -px, q12, q22, -py, -px, -py, k)
    }

    /// Construit une ellipse à partir d'une conique 3x3 symétrique.
    ///
    /// Port exact de `Ellipse::computeParameters` (`Ellipse.cpp:103-156`),
    /// invariant au facteur d'échelle et au signe de la matrice conique.
    pub fn from_conic(c: &Matrix3<f32>) -> Result<Self> {
        let par0 = c[(0, 0)];
        let par1 = 2.0 * c[(0, 1)];
        let par2 = c[(1, 1)];
        let par3 = 2.0 * c[(0, 2)];
        let par4 = 2.0 * c[(1, 2)];
        let par5 = c[(2, 2)];

        let thetarad = 0.5 * par1.atan2(par0 - par2);
        let cost = thetarad.cos();
        let sint = thetarad.sin();
        let sin_squared = sint * sint;
        let cos_squared = cost * cost;
        let cos_sin = sint * cost;

        let ao = par5;
        let au = par3 * cost + par4 * sint;
        let av = -par3 * sint + par4 * cost;
        let auu = par0 * cos_squared + par2 * sin_squared + par1 * cos_sin;
        let avv = par0 * sin_squared + par2 * cos_squared - par1 * cos_sin;

        if auu == 0.0 || avv == 0.0 || !auu.is_finite() || !avv.is_finite() {
            return Err(CctagError::EllipseFitting("conique dégénérée".into()));
        }

        let tu_centre = -au / (2.0 * auu);
        let tv_centre = -av / (2.0 * avv);
        let w_centre = ao - auu * tu_centre * tu_centre - avv * tv_centre * tv_centre;

        let cx = tu_centre * cost - tv_centre * sint;
        let cy = tu_centre * sint + tv_centre * cost;
        if !cx.is_finite() || !cy.is_finite() || cx.abs() > 1e6 || cy.abs() > 1e6 {
            return Err(CctagError::EllipseFitting("centre hors limites".into()));
        }

        let ru = -w_centre / auu;
        let rv = -w_centre / avv;
        if !ru.is_finite() || !rv.is_finite() || ru <= 0.0 || rv <= 0.0 {
            return Err(CctagError::EllipseFitting(
                "conique non définie positive".into(),
            ));
        }

        let a = ru.sqrt();
        let b = rv.sqrt();
        Self::new(Point2::new(cx, cy), a, b, thetarad)
    }

    /// Rayon de l'ellipse dans la direction globale `theta`.
    #[inline]
    pub fn radius_in_direction(&self, theta: f32) -> f32 {
        let phi = theta - self.angle;
        let cp = phi.cos();
        let sp = phi.sin();
        1.0 / (cp * cp / (self.a * self.a) + sp * sp / (self.b * self.b)).sqrt()
    }

    /// Distance radiale signée d'un point à l'ellipse : `|p - centre| - rayon(theta)`.
    #[inline]
    pub fn radial_distance(&self, p: Point2) -> f32 {
        let d = p - self.center;
        let r = d.norm();
        r - self.radius_in_direction(d.angle())
    }

    /// Périmètre rastérisé (`rasterizeEllipsePerimeter`, `EllipseFromPoints.cpp:233`).
    pub fn rasterize_perimeter(&self) -> f32 {
        let ca = self.angle.cos();
        let sa = self.angle.sin();
        let pt = |theta: f32| -> (i32, i32) {
            let x = self.a * theta.cos();
            let y = self.b * theta.sin();
            (
                (x * ca - y * sa + self.center.x).round() as i32,
                (x * sa + y * ca + self.center.y).round() as i32,
            )
        };
        let a1 = -self.b * sa - self.b * ca;
        let b1 = -self.a * ca + self.a * sa;
        let t11 = (-a1).atan2(b1);
        let t12 = t11 + PI;
        let a2 = -self.b * sa + self.b * ca;
        let b2 = -self.a * ca - self.a * sa;
        let t21 = (-a2).atan2(b2);
        let t22 = t21 + PI;

        let pt11 = pt(t11);
        let pt12 = pt(t12);
        let pt22 = pt(t22);
        let diff1 = (pt22.0 - pt11.0).abs().max((pt22.1 - pt11.1).abs()) as f32;
        let diff2 = (pt12.0 - pt22.0).abs().max((pt12.1 - pt22.1).abs()) as f32;
        (diff1 + diff2) * 2.0
    }

    /// Test `isInEllipse` de CCTag (`p^T Q p * p^T Q center > 0`).
    #[inline]
    pub fn is_in_ellipse(&self, p: Point2) -> bool {
        let c = self.conic();
        let eval_row = |x: f32, y: f32| {
            (
                c[(0, 0)] * x + c[(0, 1)] * y + c[(0, 2)],
                c[(1, 0)] * x + c[(1, 1)] * y + c[(1, 2)],
                c[(2, 0)] * x + c[(2, 1)] * y + c[(2, 2)],
            )
        };
        let (qx, qy, qw) = eval_row(p.x, p.y);
        let s1 = p.x * qx + p.y * qy + qw;
        let (cx, cy, cw) = eval_row(self.center.x, self.center.y);
        let s2 = p.x * cx + p.y * cy + cw;
        s1 * s2 > 0.0
    }

    /// Périmètre (approximation de Ramanujan, suffisante pour les tests de qualité).
    #[inline]
    pub fn perimeter(&self) -> f32 {
        PI * (3.0 * (self.a + self.b) - ((3.0 * self.a + self.b) * (self.a + 3.0 * self.b)).sqrt())
    }

    /// Test d'appartenance (y compris le contour).
    #[inline]
    pub fn contains(&self, p: Point2) -> bool {
        let d = p - self.center;
        let ct = self.angle.cos();
        let st = self.angle.sin();
        let u = ct * d.x + st * d.y;
        let v = -st * d.x + ct * d.y;
        (u * u) / (self.a * self.a) + (v * v) / (self.b * self.b) <= 1.0 + EPS
    }

    /// Abscisses des intersections de l'ellipse avec l'horizontale `y`, triées.
    pub fn intersect_horizontal(&self, y: f32) -> Vec<f32> {
        let ct = self.angle.cos();
        let st = self.angle.sin();
        let dy = y - self.center.y;
        let ia = 1.0 / (self.a * self.a);
        let ib = 1.0 / (self.b * self.b);

        let qa = ct * ct * ia + st * st * ib;
        let qb = 2.0 * ct * st * dy * (ia - ib);
        let qc = st * st * dy * dy * ia + ct * ct * dy * dy * ib - 1.0;

        let disc = qb * qb - 4.0 * qa * qc;
        if disc < 0.0 || qa.abs() < EPS {
            return Vec::new();
        }
        let root = disc.sqrt();
        let mut out = vec![
            self.center.x + (-qb - root) / (2.0 * qa),
            self.center.x + (-qb + root) / (2.0 * qa),
        ];
        out.sort_by(|a, b| a.total_cmp(b));
        out
    }

    /// Valeur algébrique de la conique en `p` (négative à l'intérieur).
    pub fn conic_value(&self, p: Point2) -> f32 {
        let conic = self.conic();
        let (x, y) = (p.x, p.y);
        conic[(0, 0)] * x * x
            + 2.0 * conic[(0, 1)] * x * y
            + 2.0 * conic[(0, 2)] * x
            + conic[(1, 1)] * y * y
            + 2.0 * conic[(1, 2)] * y
            + conic[(2, 2)]
    }

    /// Projection radiale d'un point sur le contour de l'ellipse.
    pub fn point_on_ellipse(&self, p: Point2) -> Point2 {
        let direction = p - self.center;
        let radius = direction.norm();
        if radius <= f32::EPSILON {
            return self.center;
        }
        self.center + direction * (self.radius_in_direction(direction.angle()) / radius)
    }

    /// Distance polaire point-ellipse de CCTag : `conic(p)^2 / |grad conic|^2`.
    pub fn polar_distance(&self, p: Point2) -> f32 {
        let conic = self.conic();
        let x = p.x;
        let y = p.y;
        let value = self.conic_value(p);
        let gx = conic[(0, 0)] * x + conic[(0, 1)] * y + conic[(0, 2)];
        let gy = conic[(1, 0)] * x + conic[(1, 1)] * y + conic[(1, 2)];
        let denominator = gx * gx + gy * gy;
        if denominator <= f32::EPSILON {
            return f32::INFINITY;
        }
        value * value / denominator
    }

    /// Ellipse homothétique de facteur `scale`.
    pub fn scaled(&self, scale: f32) -> Result<Self> {
        Self::new(self.center, self.a * scale, self.b * scale, self.angle)
    }

    /// Aire géométrique : `π · a · b`.
    #[inline]
    pub fn area(&self) -> f32 {
        PI * self.a * self.b
    }

    /// Excentricité dans `[0, 1)` : `sqrt(1 - (b/a)²)`.
    #[inline]
    pub fn eccentricity(&self) -> f32 {
        (1.0 - (self.b * self.b) / (self.a * self.a))
            .max(0.0)
            .sqrt()
    }

    /// Échantillonne `n` points uniformément répartis en paramètre angulaire sur le contour.
    pub fn sample_points(&self, n: usize) -> Vec<Point2> {
        if n == 0 {
            return Vec::new();
        }
        let (ca, sa) = (self.angle.cos(), self.angle.sin());
        let step = std::f32::consts::TAU / n as f32;
        (0..n)
            .map(|i| {
                let t = i as f32 * step;
                let u = self.a * t.cos();
                let v = self.b * t.sin();
                Point2::new(
                    self.center.x + ca * u - sa * v,
                    self.center.y + sa * u + ca * v,
                )
            })
            .collect()
    }

    /// Boîte englobante analytique alignée aux axes : `(min, max)`.
    pub fn bounding_box(&self) -> (Point2, Point2) {
        let (ca, sa) = (self.angle.cos(), self.angle.sin());
        let dx = (self.a * ca).hypot(self.b * sa);
        let dy = (self.a * sa).hypot(self.b * ca);
        (
            Point2::new(self.center.x - dx, self.center.y - dy),
            Point2::new(self.center.x + dx, self.center.y + dy),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invariants_and_conic_roundtrip() {
        let e = Ellipse::new(Point2::new(2.0, -1.0), 3.0, 5.0, 0.2).unwrap();
        assert!(e.a >= e.b);
        let back = Ellipse::from_conic(&e.conic()).unwrap();
        assert!((back.a - e.a).abs() < 1e-3);
        assert!((back.b - e.b).abs() < 1e-3);
        assert!((back.center.x - e.center.x).abs() < 1e-3);
        assert!((back.angle - e.angle).abs() < 1e-3);
    }

    #[test]
    fn radial_distance_and_intersections() {
        let e = Ellipse::new(Point2::new(0.0, 0.0), 4.0, 2.0, 0.0).unwrap();
        assert!(e.radial_distance(Point2::new(4.0, 0.0)).abs() < 1e-5);
        assert!(e.radial_distance(Point2::new(0.0, 2.0)).abs() < 1e-5);
        assert!(e.contains(Point2::new(3.0, 0.0)));
        assert!(!e.contains(Point2::new(5.0, 0.0)));
        let xs = e.intersect_horizontal(0.0);
        assert_eq!(xs.len(), 2);
        assert!((xs[0] + 4.0).abs() < 1e-5 && (xs[1] - 4.0).abs() < 1e-5);
    }

    #[test]
    fn rejects_degenerate() {
        assert!(Ellipse::new(Point2::default(), 0.0, 1.0, 0.0).is_err());
        assert!(Ellipse::new(Point2::default(), f32::NAN, 1.0, 0.0).is_err());
    }

    #[test]
    fn from_conic_is_scale_and_sign_invariant() {
        let e = Ellipse::new(Point2::new(100.0, -45.0), 30.0, 14.0, 0.4).unwrap();
        let c = e.conic();
        for factor in [188.5f32, -0.025f32, 1e4f32] {
            let scaled = c * factor;
            let back = Ellipse::from_conic(&scaled).unwrap();
            assert!((back.center.x - e.center.x).abs() < 1e-2);
            assert!((back.center.y - e.center.y).abs() < 1e-2);
            assert!((back.a - e.a).abs() < 1e-2);
            assert!((back.b - e.b).abs() < 1e-2);
        }
    }

    #[test]
    fn is_in_ellipse_and_rasterize_perimeter() {
        let e = Ellipse::new(Point2::new(50.0, 50.0), 20.0, 10.0, 0.0).unwrap();
        assert!(e.is_in_ellipse(Point2::new(55.0, 52.0)));
        assert!(!e.is_in_ellipse(Point2::new(75.0, 50.0)));
        let p = e.rasterize_perimeter();
        assert!((80.0..=110.0).contains(&p), "perimeter={p}");
    }

    #[test]
    fn geometry_helpers_are_exact() {
        let e = Ellipse::new(Point2::new(10.0, 20.0), 8.0, 4.0, 0.0).unwrap();
        assert!((e.area() - PI * 32.0).abs() < 1e-4);
        assert!((e.eccentricity() - 0.75f32.sqrt()).abs() < 1e-5);
        let pts = e.sample_points(16);
        assert_eq!(pts.len(), 16);
        assert!(pts.iter().all(|&pt| e.radial_distance(pt).abs() < 1e-4));
        let (bmin, bmax) = e.bounding_box();
        assert!((bmin.x - 2.0).abs() < 1e-5 && (bmax.x - 18.0).abs() < 1e-5);
        assert!((bmin.y - 16.0).abs() < 1e-5 && (bmax.y - 24.0).abs() < 1e-5);
    }
}
