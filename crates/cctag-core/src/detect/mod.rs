//! Pipeline de détection : vote, liage, fitting, assemblage (S3–S6).

mod assemble;
mod fitting;
mod flow;
mod pipeline;
mod reproject;
mod vote;

pub use fitting::{fit_ellipse, fit_ellipse_points, median};
pub use flow::{build_candidates, Candidate};
pub use pipeline::detect_pipeline;
pub use vote::vote;
pub use vote::VoteResult;
