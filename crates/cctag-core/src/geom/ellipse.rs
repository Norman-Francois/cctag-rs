//! Ellipse : paramètres géométriques comme source de vérité (ADR-0007).

use std::f32::consts::{FRAC_PI_2, PI};

use nalgebra::{Matrix2, Matrix3, SymmetricEigen};
use serde::Serialize;

use super::Point2;
use crate::error::{CctagError, Result};

const EPS: f32 = 1e-6;

/// Ellipse définie par son centre, ses demi-axes et son angle.
///
/// Invariants garantis par `new` : `a >= b > 0` et `angle` dans `(-pi/2, pi/2]`.
/// La conique 3x3 est un accesseur dérivé, jamais stockée.
#[derive(Copy, Clone, Debug, PartialEq, Serialize)]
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
    pub fn from_conic(c: &Matrix3<f32>) -> Result<Self> {
        let (c11, c12, c13) = (c[(0, 0)], c[(0, 1)], c[(0, 2)]);
        let (_, c22, c23) = (c[(1, 0)], c[(1, 1)], c[(1, 2)]);
        let denom = c11 * c22 - c12 * c12;
        if denom.abs() < EPS {
            return Err(CctagError::EllipseFitting("conique dégénérée".into()));
        }
        let cx = (c12 * c23 - c13 * c22) / denom;
        let cy = (c12 * c13 - c23 * c11) / denom;
        if !cx.is_finite() || !cy.is_finite() || cx.abs() > 1e6 || cy.abs() > 1e6 {
            return Err(CctagError::EllipseFitting("centre hors limites".into()));
        }

        let eigen = SymmetricEigen::new(Matrix2::new(c11, c12, c12, c22));
        let l1 = eigen.eigenvalues[0];
        let l2 = eigen.eigenvalues[1];
        if l1 <= EPS || l2 <= EPS {
            return Err(CctagError::EllipseFitting(
                "conique non définie positive".into(),
            ));
        }
        let a = 1.0 / l1.sqrt();
        let b = 1.0 / l2.sqrt();
        let v = eigen.eigenvectors.column(0);
        let angle = v[1].atan2(v[0]);

        Self::new(Point2::new(cx, cy), a, b, angle)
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
}
