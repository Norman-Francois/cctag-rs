//! Étapes S3–S6 du pipeline de détection géométrique :
//!
//! - **S3 ([`vote`])** : descente de champ Bresenham et vote multi-couronnes parallélisé avec réduction ordonnée `0..n`.
//! - **S4 ([`build_candidates_with_rng`], [`fit_ellipse`], [`Pcg32`])** :
//!   liage convexe local, LMeDs déterministe, croissance d'ellipse et ajustement direct de Fitzgibbon/Halir-Flusser.
//! - **S5 ([`assemble`], [`finalize_level_markers_with_rng`])** :
//!   assemblage de segments et validation stricte des `2N` anneaux.
//! - **S6 (`reproject` via [`detect_pipeline`])** : rétro-projection des niveaux grossiers vers le niveau 0.

mod assemble;
mod fitting;
mod flow;
mod pipeline;
mod reproject;
mod vote;

#[allow(deprecated)]
pub use assemble::assemble;
pub use assemble::{finalize_level_markers_with_rng, LevelMarker};
pub use fitting::{fit_ellipse, fit_ellipse_points, median, Pcg32};
pub use flow::{build_candidates, build_candidates_with_rng, Candidate};
pub use pipeline::detect_pipeline;
pub(crate) use pipeline::detect_pipeline_in_pool;
pub use vote::vote;
pub use vote::VoteResult;
