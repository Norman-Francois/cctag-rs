//! Points 2D affines en coordonnées pixels `f32` (ADR-0007 : pas de coordonnée homogène).
//!
//! Convention de repère : `(0, 0)` correspond au centre du pixel en haut à gauche, `x` vers la
//! droite et `y` vers le bas (identique à OpenCV).
//!
//! ```rust
//! use cctag_core::Point2;
//!
//! let a = Point2::new(3.0, 4.0);
//! assert!((a.norm() - 5.0).abs() < 1e-6);
//! ```

use std::ops::{Add, Mul, Sub};

#[cfg(feature = "serde")]
use serde::Serialize;

/// Point 2D en coordonnées affines, en `f32`.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct Point2 {
    pub x: f32,
    pub y: f32,
}

impl Point2 {
    #[inline]
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn norm_squared(self) -> f32 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn norm(self) -> f32 {
        self.norm_squared().sqrt()
    }

    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// Angle polaire dans `(-pi, pi]`.
    #[inline]
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }

    #[inline]
    pub fn distance_squared(self, other: Self) -> f32 {
        (self - other).norm_squared()
    }
}

impl Add for Point2 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Point2 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Mul<f32> for Point2 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_norm() {
        let a = Point2::new(3.0, 4.0);
        assert_eq!(a.norm(), 5.0);
        assert_eq!((a + Point2::new(1.0, -1.0)).x, 4.0);
        assert_eq!((a * 2.0).y, 8.0);
        assert_eq!(a.dot(Point2::new(1.0, 0.0)), 3.0);
    }
}
