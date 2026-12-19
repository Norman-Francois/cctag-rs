//! Marker bank: official ratio tables and Euclidean matching (ADR-0003).
//!
//! Contains the built-in tables from `alicevision/CCTag`:
//! - **3 crowns** (`ID_THREE_CROWNS`): 32 signatures of 5 ratios (`r_outer / r_i`),
//!   **0-based** identifiers `0..=31` in [`DetectedMarker::id`](crate::DetectedMarker::id).
//! - **4 crowns** (`ID_FOUR_CROWNS`): 128 signatures of 7 ratios,
//!   **0-based** identifiers `0..=127`.
//!
//! > **Indexing convention note**: to match C++ `CCTagMarkersBank::identify()`,
//! > [`MarkerBank::identify`] returns a **1-based** identifier (`1..=32`), whereas
//! > the full pipeline ([`detect`](crate::detect)) returns **0-based** IDs matching `CCTag::id()`.
//!
//! # Example
//!
//! ```rust
//! use cctag_core::MarkerBank;
//!
//! let bank = MarkerBank::new(3)?;
//! assert_eq!(bank.len(), 32);
//!
//! // Signature at index 0 (0-based) identifies as 1 (1-based) via `identify()`.
//! let sig0 = bank.signature(0).unwrap();
//! assert_eq!(bank.identify(sig0)?, 1);
//! # Ok::<(), cctag_core::CctagError>(())
//! ```

use std::io::Read;

use crate::error::{CctagError, Result};

#[path = "bank_tables.rs"]
mod tables;
pub use tables::{ID_FOUR_CROWNS, ID_THREE_CROWNS};

/// Maximum Euclidean distance accepted by `identify()` (C++ threshold: `0.6f`).
pub const MAX_IDENTIFICATION_DISTANCE: f32 = 0.6;

/// Bank of marker radius-ratio signatures.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerBank {
    signatures: Vec<Vec<f32>>,
}

impl MarkerBank {
    /// Returns the built-in bank for `n_crowns` crowns (3 or 4).
    pub fn new(n_crowns: usize) -> Result<Self> {
        let signatures = match n_crowns {
            3 => ID_THREE_CROWNS
                .iter()
                .map(|s| s.to_vec())
                .collect::<Vec<_>>(),
            4 => ID_FOUR_CROWNS
                .iter()
                .map(|s| s.to_vec())
                .collect::<Vec<_>>(),
            _ => {
                return Err(CctagError::Bank(format!(
                    "built-in marker bank unavailable for {n_crowns} crowns (expected 3 or 4)"
                )))
            }
        };
        Ok(Self { signatures })
    }

    /// Reads a marker bank from a text stream (one whitespace-separated signature per line).
    pub fn from_reader<R: Read>(reader: R) -> Result<Self> {
        let mut text = String::new();
        let mut reader = reader;
        reader.read_to_string(&mut text).map_err(CctagError::Io)?;
        let signatures = text
            .lines()
            .filter_map(|line| {
                let values: Vec<f32> = line
                    .split_whitespace()
                    .filter_map(|token| token.parse::<f32>().ok())
                    .collect();
                if values.is_empty() {
                    None
                } else {
                    Some(values)
                }
            })
            .collect::<Vec<_>>();
        if signatures.is_empty() {
            return Err(CctagError::Bank("marker bank is empty".into()));
        }
        Ok(Self { signatures })
    }

    /// Number of signatures in the bank.
    #[inline]
    pub fn len(&self) -> usize {
        self.signatures.len()
    }

    /// Returns `true` if the bank contains no signatures.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.signatures.is_empty()
    }

    /// Returns the signature associated with a 0-based `index`.
    #[inline]
    pub fn signature(&self, index: usize) -> Option<&[f32]> {
        self.signatures.get(index).map(Vec::as_slice)
    }

    /// Returns all signatures stored in the bank.
    #[inline]
    pub fn signatures(&self) -> &[Vec<f32>] {
        &self.signatures
    }

    /// Identifies a marker signature and returns its **1-based** ID, matching C++.
    ///
    /// Distance is Euclidean over the shared prefix length of both vectors;
    /// any distance greater than [`MAX_IDENTIFICATION_DISTANCE`] (`0.6`) returns an error.
    pub fn identify(&self, marker: &[f32]) -> Result<usize> {
        let (distance, index) = self.distance(marker);
        if !distance.is_finite() {
            return Err(CctagError::Bank("signature is empty".into()));
        }
        if distance > MAX_IDENTIFICATION_DISTANCE {
            return Err(CctagError::Bank("unknown signature".into()));
        }
        Ok(index + 1)
    }

    /// **0-based** variant of [`MarkerBank::identify`] (`0..len`), matching
    /// [`DetectedMarker::id`](crate::DetectedMarker::id).
    pub fn identify_zero_based(&self, marker: &[f32]) -> Result<usize> {
        self.identify(marker).map(|id| id - 1)
    }

    /// Minimum Euclidean distance to a signature in the bank, returning `(distance, index)`.
    pub fn distance(&self, marker: &[f32]) -> (f32, usize) {
        if marker.is_empty() {
            return (f32::NAN, 0);
        }
        let mut best = (f32::INFINITY, 0usize);
        for (i, signature) in self.signatures.iter().enumerate() {
            let n = marker.len().min(signature.len());
            let mut sum = 0.0f32;
            for j in 0..n {
                let d = marker[j] - signature[j];
                sum += d * d;
            }
            let distance = sum.sqrt();
            if distance < best.0 {
                best = (distance, i);
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_tables() {
        assert_eq!(ID_THREE_CROWNS.len(), 32);
        assert_eq!(ID_FOUR_CROWNS.len(), 128);
        assert_eq!(ID_THREE_CROWNS[0][0], 2.0);
        assert_eq!(ID_FOUR_CROWNS[127][6], 1.136364);
    }

    #[test]
    fn identify_exact_and_reject() {
        let bank = MarkerBank::new(3).unwrap();
        assert_eq!(bank.len(), 32);
        assert_eq!(bank.identify(&ID_THREE_CROWNS[0]).unwrap(), 1);
        assert_eq!(bank.identify_zero_based(&ID_THREE_CROWNS[0]).unwrap(), 0);
        assert_eq!(bank.identify(&ID_THREE_CROWNS[31]).unwrap(), 32);
        assert_eq!(bank.identify_zero_based(&ID_THREE_CROWNS[31]).unwrap(), 31);
        assert!(bank.identify(&[9.0, 9.0, 9.0, 9.0, 9.0]).is_err());
    }

    #[test]
    fn identify_four_crowns() {
        let bank = MarkerBank::new(4).unwrap();
        assert_eq!(bank.identify(&ID_FOUR_CROWNS[100]).unwrap(), 101);
    }

    #[test]
    fn reader_roundtrip() {
        let text = "2.0 1.666667 1.428571 1.25 1.111111\n9.0 8.0 7.0 6.0 5.0\n";
        let bank = MarkerBank::from_reader(text.as_bytes()).unwrap();
        assert_eq!(bank.len(), 2);
        assert_eq!(bank.identify(&ID_THREE_CROWNS[0]).unwrap(), 1);
    }
}
