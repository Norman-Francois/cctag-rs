//! 2D geometric primitives: [`Point2`], [`Ellipse`], and
//! [`EdgePoint`] / [`EdgeId`].
//!
//! All coordinates use the OpenCV image convention (`(0, 0)` at the center of the
//! top-left pixel, `x` pointing right, `y` pointing down) and enforce the [`Ellipse`]
//! invariants (`a >= b > 0`, `angle ∈ (-π/2, π/2]`).

mod edge_point;
mod ellipse;
mod point;

pub use edge_point::{EdgeId, EdgePoint};
pub use ellipse::Ellipse;
pub use point::Point2;
