//! Couche image : pyramide multi-résolution (`S1`), Canny 9×9 (`S2`) et collection indexée.
//!
//! - [`Pyramid`](crate::imaging::Pyramid) / [`PyramidLevel`](crate::imaging::PyramidLevel) :
//!   construction multi-échelle `INTER_LINEAR` parallélisée par lignes.
//! - [`canny`](crate::imaging::canny) / [`EdgeMap`](crate::imaging::EdgeMap) : corrélation 9×9
//!   déterministe (`0 ULP` vs séquentiel), magnitude `L2` arrondie, suppression non-maxima,
//!   hystérésis et amincissement 2 passes par LUT.
//! - [`EdgePointCollection`](crate::imaging::EdgePointCollection) : stockage contigu des points de
//!   contour et grille compacte `4 o/px`.

mod canny;
mod edges;
mod pyramid;

pub use canny::{canny, EdgeMap};
pub use edges::EdgePointCollection;
pub use pyramid::{Pyramid, PyramidLevel};
