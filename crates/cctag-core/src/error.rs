//! Typed core errors ([`CctagError`]) without exceptions or magic return codes (ADR-0009).

use thiserror::Error;

/// Public errors returned by the detection pipeline and marker bank.
#[non_exhaustive]
#[derive(Debug, Error)]
pub enum CctagError {
    /// Empty image, dimensions incompatible with Canny (`< 3×3`), or decoding failure.
    #[error("invalid image: {0}")]
    InvalidImage(String),

    /// Empty bank, invalid format, or unknown signature during an explicit lookup.
    #[error("marker bank: {0}")]
    Bank(String),

    /// Insufficient points (`< 5`), collinear points, or degenerate conic during ellipse fitting.
    #[error("ellipse fitting: {0}")]
    EllipseFitting(String),

    /// Failure during radial cut extraction, homography refinement, or Orazio voting.
    #[error("identification: {0}")]
    Identification(String),

    /// I/O error while reading a marker bank or image file.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Invalid or inconsistent parameter detected by [`Params::validate`](crate::Params::validate).
    #[error("configuration: {0}")]
    Config(String),
}

/// Alias for `Result<T, CctagError>` used throughout the crate.
pub type Result<T> = std::result::Result<T, CctagError>;

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send_sync_static<T: Send + Sync + 'static>() {}

    #[test]
    fn cctag_error_is_send_sync_static() {
        assert_send_sync_static::<CctagError>();
    }
}
