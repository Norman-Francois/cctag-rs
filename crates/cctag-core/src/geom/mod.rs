//! Primitives géométriques 2D : [`Point2`], [`Ellipse`] et
//! [`EdgePoint`] / [`EdgeId`].
//!
//! Toutes les coordonnées utilisent le repère image OpenCV (`(0, 0)` au centre du pixel
//! haut-gauche, axe `x` vers la droite, axe `y` vers le bas) et garantissent les
//! invariants d'[`Ellipse`] (`a >= b > 0`, `angle ∈ (-π/2, π/2]`).

mod edge_point;
mod ellipse;
mod point;

pub use edge_point::{EdgeId, EdgePoint};
pub use ellipse::Ellipse;
pub use point::Point2;
