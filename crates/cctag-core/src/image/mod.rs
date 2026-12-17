//! Couche image : pyramide, Canny, collection de points (S1–S2).

mod canny;
mod edges;
mod pyramid;

pub use canny::{canny, EdgeMap};
pub use edges::EdgePointCollection;
pub use pyramid::{Pyramid, PyramidLevel};
