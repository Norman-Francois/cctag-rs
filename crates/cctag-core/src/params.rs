//! Detection parameters ([`Params`]) and heuristic constants.
//!
//! Default values mirror `cctag::Parameters` (`Params.hpp`), extended with
//! parallelism and memory controls ([`Params::num_threads`],
//! [`Params::max_concurrent_images`]). There is no mutable global override (ADR-0004).
//!
//! For full details on all 33 fields and recommended presets, see the
//! [Parameters Reference](https://norman-francois.github.io/cctag-rs/reference/parameters/).
//!
//! # Example and validation
//!
//! ```rust
//! use cctag_core::Params;
//!
//! let params = Params {
//!     n_crowns: 3,
//!     num_threads: Some(4),
//!     max_concurrent_images: 2,
//!     ..Params::default()
//! };
//! assert!(params.validate().is_ok());
//!
//! let invalid = Params { num_threads: Some(0), ..Params::default() };
//! assert!(invalid.validate().is_err());
//! ```

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Complete detection pipeline parameters. No global overrides exist (ADR-0004).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Params {
    /// Low Canny hysteresis threshold, normalized.
    pub canny_thr_low: f32,
    /// High Canny hysteresis threshold, normalized.
    pub canny_thr_high: f32,
    /// Maximum search distance along a field line, in pixels.
    pub dist_search: usize,
    /// Minimum squared gradient magnitude during voting.
    pub thr_gradient_mag_in_vote: i32,
    /// Maximum angle threshold between consecutive gradients (`0.0` = CCTag default).
    pub angle_voting: f32,
    /// Maximum distance ratio between consecutive crown edge points during voting.
    pub ratio_voting: f32,
    /// Minimum average vote threshold.
    pub average_vote_min: f32,
    /// Maximum median distance to the contour to accept a fitted ellipse.
    pub thr_median_distance_ellipse: f32,
    /// Maximum number of seeds processed (floor of `max(height / 2, maximum_nb_seeds)`).
    pub maximum_nb_seeds: usize,
    /// Maximum number of candidates kept after the first loop.
    pub maximum_nb_candidates_loop_two: usize,
    /// Number of marker crowns/rings (3 or 4).
    pub n_crowns: usize,
    /// Minimum number of points required to keep a segment candidate.
    pub min_points_segment_candidate: usize,
    /// Minimum number of votes required for an edge point to become a seed.
    pub min_votes_to_select_candidate: usize,
    /// Outlier rejection threshold (LMeDs).
    pub thresh_robust_estimation_of_outer_ellipse: f32,
    /// Elliptic hull half-width during ellipse growing.
    pub ellipse_growing_elliptic_hull_width: f32,
    /// Linking window size on the inner elliptic segment.
    pub window_size_on_inner_elliptic_segment: usize,
    /// Number of multi-resolution pyramid layers built.
    pub number_of_multires_layers: usize,
    /// Number of multi-resolution pyramid layers processed.
    pub number_of_processed_multires_layers: usize,
    /// Number of points sampled on the outer ellipse.
    pub n_samples_outer_ellipse: usize,
    /// Number of radial cuts selected during identification.
    pub num_cuts_in_ident_step: usize,
    /// Number of samples used for subpixel outer-edge refinement.
    pub num_samples_outer_edge_points_refinement: usize,
    /// Number of cut-selection trials.
    ///
    /// Kept for JSON/API compatibility with CCTag; unused in the current implementation.
    pub cuts_selection_trials: usize,
    /// Length of a radial cut in samples (`>= 2`, default `100`).
    pub sample_cut_length: usize,
    /// Side length of the center-refinement search grid (odd and `>= 5`).
    pub imaged_center_n_grid_sample: usize,
    /// Relative size of the center search grid with respect to the major axis (`> 0.0`, finite).
    pub imaged_center_neighbour_size: f32,
    /// Minimum identification probability required for [`DetectionStatus::Reliable`](crate::DetectionStatus::Reliable).
    pub min_ident_proba: f32,
    /// Whether to use Levenberg-Marquardt for center optimization.
    ///
    /// Kept for JSON/API compatibility with CCTag; unused in the current implementation.
    pub use_lm_dif: bool,
    /// Search for a complementary second segment when quality is intermediate.
    pub search_for_another_segment: bool,
    /// Run the identification stage (S7). Set to `false` for localization only.
    pub do_identification: bool,
    /// Maximum number of allocated edge points.
    ///
    /// Kept for JSON/API compatibility with CCTag; unused in the current implementation.
    pub max_edges: u32,
    /// Local PRNG seed ensuring deterministic execution (ADR-0005).
    pub seed: u64,
    /// CPU thread count (`None` = automatic, `Some(1)` = sequential, `Some(n)` = `n` threads).
    pub num_threads: Option<usize>,
    /// Maximum number of images decoded/processed concurrently in batch mode (`>= 1`).
    pub max_concurrent_images: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            canny_thr_low: 0.01,
            canny_thr_high: 0.04,
            dist_search: 30,
            thr_gradient_mag_in_vote: 2500,
            angle_voting: 0.0,
            ratio_voting: 4.0,
            average_vote_min: 0.0,
            thr_median_distance_ellipse: 3.0,
            maximum_nb_seeds: 500,
            maximum_nb_candidates_loop_two: 40,
            n_crowns: 3,
            min_points_segment_candidate: 10,
            min_votes_to_select_candidate: 3,
            thresh_robust_estimation_of_outer_ellipse: 30.0,
            ellipse_growing_elliptic_hull_width: 2.3,
            window_size_on_inner_elliptic_segment: 20,
            number_of_multires_layers: 4,
            number_of_processed_multires_layers: 4,
            n_samples_outer_ellipse: 150,
            num_cuts_in_ident_step: 22,
            num_samples_outer_edge_points_refinement: 20,
            cuts_selection_trials: 500,
            sample_cut_length: 100,
            imaged_center_n_grid_sample: 5,
            imaged_center_neighbour_size: 0.20,
            min_ident_proba: 1e-6,
            use_lm_dif: true,
            search_for_another_segment: true,
            do_identification: true,
            max_edges: 20_000,
            seed: 271_828,
            num_threads: None,
            max_concurrent_images: 2,
        }
    }
}

impl Params {
    /// Creates a standard configuration for `n_crowns` crowns (`3` or `4`).
    pub fn new(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            ..Self::default()
        }
    }

    /// Default configuration for 3-crown markers (`32` IDs, `0..=31`).
    pub fn three_crowns() -> Self {
        Self::new(3)
    }

    /// Default configuration for 4-crown markers (`128` IDs, `0..=127`).
    pub fn four_crowns() -> Self {
        Self::new(4)
    }

    /// Preset for very large markers close to the camera (`5` pyramid layers).
    pub fn for_large_markers(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            number_of_multires_layers: 5,
            number_of_processed_multires_layers: 5,
            ..Self::default()
        }
    }

    /// Preset for low-contrast or underexposed images (lowered Canny and vote thresholds).
    pub fn for_low_contrast(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            canny_thr_low: 0.005,
            canny_thr_high: 0.02,
            thr_gradient_mag_in_vote: 1200,
            ..Self::default()
        }
    }

    /// Low-memory preset (`max_concurrent_images = 1`) for constrained machines.
    pub fn low_memory(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            max_concurrent_images: 1,
            ..Self::default()
        }
    }

    /// Pure geometric localization preset with Orazio identification disabled.
    pub fn localize_only(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            do_identification: false,
            ..Self::default()
        }
    }

    /// Sets the CPU thread count (`None` = auto, `Some(1)` = sequential).
    pub fn with_threads(mut self, num_threads: Option<usize>) -> Self {
        self.num_threads = num_threads;
        self
    }

    /// Sets the maximum number of images processed concurrently in batch mode.
    pub fn with_max_concurrent_images(mut self, max_concurrent_images: usize) -> Self {
        self.max_concurrent_images = max_concurrent_images;
        self
    }

    /// Sets the number of pyramid layers built and processed.
    pub fn with_layers(mut self, layers: usize) -> Self {
        self.number_of_multires_layers = layers;
        self.number_of_processed_multires_layers = layers;
        self
    }

    /// Sets the local `Pcg32` PRNG seed.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Enables or disables the Orazio identification stage (S7).
    pub fn with_identification(mut self, do_identification: bool) -> Self {
        self.do_identification = do_identification;
        self
    }

    /// Number of concentric circles (`2 × n_crowns`).
    #[inline]
    pub fn n_circles(&self) -> usize {
        2 * self.n_crowns
    }

    /// Returns whether intra-image CPU parallelism is enabled for this configuration.
    #[inline]
    pub(crate) fn use_parallel(&self) -> bool {
        cfg!(feature = "parallel") && self.num_threads != Some(1)
    }

    /// Validates parameter consistency and bounds.
    pub fn validate(&self) -> std::result::Result<(), crate::error::CctagError> {
        if self.num_threads == Some(0) {
            return Err(crate::error::CctagError::Config(
                "num_threads must be >= 1".into(),
            ));
        }
        if self.max_concurrent_images == 0 {
            return Err(crate::error::CctagError::Config(
                "max_concurrent_images must be >= 1".into(),
            ));
        }
        if self.n_crowns == 0 || (self.n_crowns != 3 && self.n_crowns != 4) {
            return Err(crate::error::CctagError::Config(
                "n_crowns must be 3 or 4".into(),
            ));
        }
        if self.number_of_multires_layers == 0 {
            return Err(crate::error::CctagError::Config(
                "number_of_multires_layers must be >= 1".into(),
            ));
        }
        if self.number_of_processed_multires_layers == 0 {
            return Err(crate::error::CctagError::Config(
                "number_of_processed_multires_layers must be >= 1".into(),
            ));
        }
        if self.number_of_processed_multires_layers > self.number_of_multires_layers {
            return Err(crate::error::CctagError::Config(
                "number_of_processed_multires_layers must be <= number_of_multires_layers".into(),
            ));
        }
        if self.imaged_center_n_grid_sample < 5
            || self.imaged_center_n_grid_sample.is_multiple_of(2)
        {
            return Err(crate::error::CctagError::Config(
                "imaged_center_n_grid_sample must be odd and >= 5".into(),
            ));
        }
        if !self.canny_thr_low.is_finite()
            || !self.canny_thr_high.is_finite()
            || self.canny_thr_low < 0.0
        {
            return Err(crate::error::CctagError::Config(
                "Canny thresholds must be finite and >= 0.0".into(),
            ));
        }
        if self.canny_thr_low.partial_cmp(&self.canny_thr_high) != Some(std::cmp::Ordering::Less) {
            return Err(crate::error::CctagError::Config(
                "canny_thr_low must be strictly less than canny_thr_high".into(),
            ));
        }
        if self.sample_cut_length < 2 {
            return Err(crate::error::CctagError::Config(
                "sample_cut_length must be >= 2".into(),
            ));
        }
        if self.num_samples_outer_edge_points_refinement < 2 {
            return Err(crate::error::CctagError::Config(
                "num_samples_outer_edge_points_refinement must be >= 2".into(),
            ));
        }
        if !self.imaged_center_neighbour_size.is_finite()
            || self.imaged_center_neighbour_size <= 0.0
        {
            return Err(crate::error::CctagError::Config(
                "imaged_center_neighbour_size must be finite and > 0.0".into(),
            ));
        }
        Ok(())
    }

    // --- Heuristics retained for compatibility (ADR-0008) ---------------------

    /// Legacy rejection table: `(max_quality, min_real_points, max_real_points)`.
    /// A final upper bound of `+inf` means "no upper bound".
    pub const REAL_SIZE_REJECTION: [(f32, f32, f32); 5] = [
        (0.35, 300.0, f32::INFINITY),
        (0.45, 200.0, 300.0),
        (0.50, 100.0, 200.0),
        (0.50, 70.0, 100.0),
        (0.96, 50.0, 70.0),
    ];
    /// Below this number of real outer-contour points, a candidate is rejected.
    pub const ABSOLUTE_MIN_REAL_SIZE: f32 = 50.0;

    /// Returns `true` if a candidate should be rejected due to insufficient outer-ellipse points.
    pub fn rejects_for_insufficient_outer_points(quality: f32, real_points: f32) -> bool {
        if real_points < Self::ABSOLUTE_MIN_REAL_SIZE {
            return true;
        }
        Self::REAL_SIZE_REJECTION
            .iter()
            .any(|&(qmax, lo, hi)| quality <= qmax && real_points >= lo && real_points < hi)
    }

    /// Search radius multiplier when assembling two complementary segments.
    pub const ASSEMBLY_SEARCH_RADIUS_FACTOR: f32 = 2.5;
    /// Minimum flow-length ratio between two segments eligible for assembly.
    pub const ASSEMBLY_FLOW_LENGTH_MIN_RATIO: f32 = 0.666;
    /// Maximum flow-length ratio between two segments eligible for assembly.
    pub const ASSEMBLY_FLOW_LENGTH_MAX_RATIO: f32 = 1.5;
    /// Lower quality bound of the window triggering complementary-segment search.
    pub const ASSEMBLY_QUALITY_MIN: f32 = 0.25;
    /// Upper quality bound of the window triggering complementary-segment search.
    pub const ASSEMBLY_QUALITY_MAX: f32 = 0.70;

    /// Minimum semi-axis ratio (`b / a`) allowed during candidate creation.
    pub const AXIS_RATIO_LOOSE_MIN: f32 = 0.05;
    /// Maximum semi-axis ratio (`a / b`) allowed during candidate creation.
    pub const AXIS_RATIO_LOOSE_MAX: f32 = 20.0;
    /// Minimum semi-axis ratio (`b / a`) allowed during final validation.
    pub const AXIS_RATIO_STRICT_MIN: f32 = 0.125;
    /// Maximum semi-axis ratio (`a / b`) allowed during final validation.
    pub const AXIS_RATIO_STRICT_MAX: f32 = 8.0;

    /// Elliptic hull width used during final S5 validation.
    pub const RETRO_HULL_WIDTH: f32 = 3.6;
    /// Maximum number of outlier-removal iterations.
    pub const OUTLIER_MAX_ITERATIONS: usize = 60;
    /// Outlier threshold used during full-resolution reprojection.
    pub const RETRO_OUTLIER_THRESHOLD: f32 = 20.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_cctag() {
        let p = Params::default();
        assert_eq!(p.n_crowns, 3);
        assert_eq!(p.n_circles(), 6);
        assert_eq!(p.thr_gradient_mag_in_vote, 2500);
        assert!((p.canny_thr_high - 0.04).abs() < 1e-7);
        assert_eq!(p.maximum_nb_candidates_loop_two, 40);
        assert!(p.validate().is_ok());
    }

    #[test]
    fn legacy_quality_heuristic() {
        assert!(Params::rejects_for_insufficient_outer_points(0.30, 300.0));
        // Legacy band: quality <= 0.96 and 50 <= points < 70 -> rejected.
        assert!(Params::rejects_for_insufficient_outer_points(0.95, 60.0));
        // Above 0.96, this band no longer applies.
        assert!(!Params::rejects_for_insufficient_outer_points(0.97, 60.0));
        assert!(Params::rejects_for_insufficient_outer_points(0.95, 40.0));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_roundtrip() {
        let p = Params::default();
        let json = serde_json::to_string(&p).unwrap();
        let back: Params = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn presets_and_builders_validate_cleanly() {
        for p in [
            Params::three_crowns(),
            Params::four_crowns(),
            Params::for_large_markers(3),
            Params::for_low_contrast(3),
            Params::low_memory(4),
            Params::localize_only(3),
            Params::three_crowns()
                .with_threads(Some(2))
                .with_max_concurrent_images(1)
                .with_layers(5)
                .with_seed(42)
                .with_identification(false),
        ] {
            assert!(p.validate().is_ok());
        }
    }

    #[test]
    fn validate_rejects_invalid_boundaries() {
        let invalid_cases = [
            Params {
                number_of_multires_layers: 0,
                number_of_processed_multires_layers: 0,
                ..Params::default()
            },
            Params {
                number_of_multires_layers: 4,
                number_of_processed_multires_layers: 0,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 1,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 3,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 4,
                ..Params::default()
            },
            Params {
                canny_thr_low: -0.01,
                ..Params::default()
            },
            Params {
                canny_thr_low: f32::NAN,
                ..Params::default()
            },
            Params {
                canny_thr_low: f32::NEG_INFINITY,
                ..Params::default()
            },
            Params {
                canny_thr_high: f32::INFINITY,
                ..Params::default()
            },
            Params {
                sample_cut_length: 0,
                ..Params::default()
            },
            Params {
                sample_cut_length: 1,
                ..Params::default()
            },
            Params {
                num_samples_outer_edge_points_refinement: 0,
                ..Params::default()
            },
            Params {
                num_samples_outer_edge_points_refinement: 1,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: 0.0,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: -0.1,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: f32::NAN,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: f32::INFINITY,
                ..Params::default()
            },
        ];
        for (idx, p) in invalid_cases.iter().enumerate() {
            assert!(
                p.validate().is_err(),
                "invalid case #{idx} unexpectedly validated: {p:?}"
            );
        }

        let valid_min = Params {
            number_of_multires_layers: 1,
            number_of_processed_multires_layers: 1,
            imaged_center_n_grid_sample: 5,
            canny_thr_low: 0.0,
            canny_thr_high: 0.01,
            sample_cut_length: 2,
            num_samples_outer_edge_points_refinement: 2,
            imaged_center_neighbour_size: 0.01,
            ..Params::default()
        };
        assert!(valid_min.validate().is_ok());
    }
}
