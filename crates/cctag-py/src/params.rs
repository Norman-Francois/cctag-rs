//! PyO3 exposure of `Params` (33 parameters + presets) and `MarkerBank`.

use std::fs::File;
use std::path::PathBuf;

use cctag_core::{MarkerBank, Params};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::InvalidParamsError;

/// Explicit detection pipeline configuration (33 fields, presets, copy, pickle, JSON).
///
/// Mutating attributes after construction does not revalidate immediately; call `validate()`
/// or pass the instance to `Detector` / `detect`. Use `num_threads=None` for automatic
/// threading (`num_threads=0` raises `InvalidParamsError`).
#[pyclass(name = "Params", module = "cctag._cctag", from_py_object)]
#[derive(Clone, Debug, PartialEq)]
pub struct PyParams {
    pub(crate) inner: Params,
}

macro_rules! impl_py_params {
    ( $( ($field:ident, $setter:ident, $ty:ty) ),* $(,)? ) => {
        #[pymethods]
        impl PyParams {
            #[allow(clippy::too_many_arguments)]
            #[new]
            #[pyo3(signature = (
                *,
                canny_thr_low=None,
                canny_thr_high=None,
                dist_search=None,
                thr_gradient_mag_in_vote=None,
                angle_voting=None,
                ratio_voting=None,
                average_vote_min=None,
                thr_median_distance_ellipse=None,
                maximum_nb_seeds=None,
                maximum_nb_candidates_loop_two=None,
                n_crowns=None,
                min_points_segment_candidate=None,
                min_votes_to_select_candidate=None,
                thresh_robust_estimation_of_outer_ellipse=None,
                ellipse_growing_elliptic_hull_width=None,
                window_size_on_inner_elliptic_segment=None,
                number_of_multires_layers=None,
                number_of_processed_multires_layers=None,
                n_samples_outer_ellipse=None,
                num_cuts_in_ident_step=None,
                num_samples_outer_edge_points_refinement=None,
                cuts_selection_trials=None,
                sample_cut_length=None,
                imaged_center_n_grid_sample=None,
                imaged_center_neighbour_size=None,
                min_ident_proba=None,
                use_lm_dif=None,
                search_for_another_segment=None,
                do_identification=None,
                max_edges=None,
                seed=None,
                num_threads=None,
                max_concurrent_images=None,
            ))]
            fn new(
                canny_thr_low: Option<f32>,
                canny_thr_high: Option<f32>,
                dist_search: Option<usize>,
                thr_gradient_mag_in_vote: Option<i32>,
                angle_voting: Option<f32>,
                ratio_voting: Option<f32>,
                average_vote_min: Option<f32>,
                thr_median_distance_ellipse: Option<f32>,
                maximum_nb_seeds: Option<usize>,
                maximum_nb_candidates_loop_two: Option<usize>,
                n_crowns: Option<usize>,
                min_points_segment_candidate: Option<usize>,
                min_votes_to_select_candidate: Option<usize>,
                thresh_robust_estimation_of_outer_ellipse: Option<f32>,
                ellipse_growing_elliptic_hull_width: Option<f32>,
                window_size_on_inner_elliptic_segment: Option<usize>,
                number_of_multires_layers: Option<usize>,
                number_of_processed_multires_layers: Option<usize>,
                n_samples_outer_ellipse: Option<usize>,
                num_cuts_in_ident_step: Option<usize>,
                num_samples_outer_edge_points_refinement: Option<usize>,
                cuts_selection_trials: Option<usize>,
                sample_cut_length: Option<usize>,
                imaged_center_n_grid_sample: Option<usize>,
                imaged_center_neighbour_size: Option<f32>,
                min_ident_proba: Option<f32>,
                use_lm_dif: Option<bool>,
                search_for_another_segment: Option<bool>,
                do_identification: Option<bool>,
                max_edges: Option<u32>,
                seed: Option<u64>,
                num_threads: Option<usize>,
                max_concurrent_images: Option<usize>,
            ) -> PyResult<Self> {
                let mut p = Params::default();
                if let Some(v) = canny_thr_low {
                    p.canny_thr_low = v;
                }
                if let Some(v) = canny_thr_high {
                    p.canny_thr_high = v;
                }
                if let Some(v) = dist_search {
                    p.dist_search = v;
                }
                if let Some(v) = thr_gradient_mag_in_vote {
                    p.thr_gradient_mag_in_vote = v;
                }
                if let Some(v) = angle_voting {
                    p.angle_voting = v;
                }
                if let Some(v) = ratio_voting {
                    p.ratio_voting = v;
                }
                if let Some(v) = average_vote_min {
                    p.average_vote_min = v;
                }
                if let Some(v) = thr_median_distance_ellipse {
                    p.thr_median_distance_ellipse = v;
                }
                if let Some(v) = maximum_nb_seeds {
                    p.maximum_nb_seeds = v;
                }
                if let Some(v) = maximum_nb_candidates_loop_two {
                    p.maximum_nb_candidates_loop_two = v;
                }
                if let Some(v) = n_crowns {
                    p.n_crowns = v;
                }
                if let Some(v) = min_points_segment_candidate {
                    p.min_points_segment_candidate = v;
                }
                if let Some(v) = min_votes_to_select_candidate {
                    p.min_votes_to_select_candidate = v;
                }
                if let Some(v) = thresh_robust_estimation_of_outer_ellipse {
                    p.thresh_robust_estimation_of_outer_ellipse = v;
                }
                if let Some(v) = ellipse_growing_elliptic_hull_width {
                    p.ellipse_growing_elliptic_hull_width = v;
                }
                if let Some(v) = window_size_on_inner_elliptic_segment {
                    p.window_size_on_inner_elliptic_segment = v;
                }
                if let Some(v) = number_of_multires_layers {
                    p.number_of_multires_layers = v;
                }
                if let Some(v) = number_of_processed_multires_layers {
                    p.number_of_processed_multires_layers = v;
                }
                if let Some(v) = n_samples_outer_ellipse {
                    p.n_samples_outer_ellipse = v;
                }
                if let Some(v) = num_cuts_in_ident_step {
                    p.num_cuts_in_ident_step = v;
                }
                if let Some(v) = num_samples_outer_edge_points_refinement {
                    p.num_samples_outer_edge_points_refinement = v;
                }
                if let Some(v) = cuts_selection_trials {
                    p.cuts_selection_trials = v;
                }
                if let Some(v) = sample_cut_length {
                    p.sample_cut_length = v;
                }
                if let Some(v) = imaged_center_n_grid_sample {
                    p.imaged_center_n_grid_sample = v;
                }
                if let Some(v) = imaged_center_neighbour_size {
                    p.imaged_center_neighbour_size = v;
                }
                if let Some(v) = min_ident_proba {
                    p.min_ident_proba = v;
                }
                if let Some(v) = use_lm_dif {
                    p.use_lm_dif = v;
                }
                if let Some(v) = search_for_another_segment {
                    p.search_for_another_segment = v;
                }
                if let Some(v) = do_identification {
                    p.do_identification = v;
                }
                if let Some(v) = max_edges {
                    p.max_edges = v;
                }
                if let Some(v) = seed {
                    p.seed = v;
                }
                if num_threads.is_some() {
                    p.num_threads = num_threads;
                }
                if let Some(v) = max_concurrent_images {
                    p.max_concurrent_images = v;
                }
                p.validate().map_err(crate::map_core_error)?;
                Ok(Self { inner: p })
            }

            // --- Presets ---

            /// Default parameters for 3-crown markers (32 IDs, `0..=31`).
            #[classmethod]
            fn three_crowns(_cls: &Bound<'_, pyo3::types::PyType>) -> Self {
                Self {
                    inner: Params::three_crowns(),
                }
            }

            /// Default parameters for 4-crown markers (128 IDs, `0..=127`).
            #[classmethod]
            fn four_crowns(_cls: &Bound<'_, pyo3::types::PyType>) -> Self {
                Self {
                    inner: Params::four_crowns(),
                }
            }

            /// Preset for very large close-up markers (5 pyramid layers).
            #[classmethod]
            #[pyo3(signature = (n_crowns=3))]
            fn for_large_markers(
                _cls: &Bound<'_, pyo3::types::PyType>,
                n_crowns: usize,
            ) -> PyResult<Self> {
                let p = Params::for_large_markers(n_crowns);
                p.validate().map_err(crate::map_core_error)?;
                Ok(Self { inner: p })
            }

            /// Preset for dim or low-contrast scenes (lowered Canny and vote thresholds).
            #[classmethod]
            #[pyo3(signature = (n_crowns=3))]
            fn for_low_contrast(
                _cls: &Bound<'_, pyo3::types::PyType>,
                n_crowns: usize,
            ) -> PyResult<Self> {
                let p = Params::for_low_contrast(n_crowns);
                p.validate().map_err(crate::map_core_error)?;
                Ok(Self { inner: p })
            }

            /// Preset minimizing peak RAM on batch jobs (`max_concurrent_images=1`).
            #[classmethod]
            #[pyo3(signature = (n_crowns=3))]
            fn low_memory(
                _cls: &Bound<'_, pyo3::types::PyType>,
                n_crowns: usize,
            ) -> PyResult<Self> {
                let p = Params::low_memory(n_crowns);
                p.validate().map_err(crate::map_core_error)?;
                Ok(Self { inner: p })
            }

            /// Geometric localization preset with Orazio identification disabled.
            #[classmethod]
            #[pyo3(signature = (n_crowns=3))]
            fn localize_only(
                _cls: &Bound<'_, pyo3::types::PyType>,
                n_crowns: usize,
            ) -> PyResult<Self> {
                let p = Params::localize_only(n_crowns);
                p.validate().map_err(crate::map_core_error)?;
                Ok(Self { inner: p })
            }

            // --- Methods ---

            /// Validate parameter ranges and invariants; raises `InvalidParamsError` on failure.
            fn validate(&self) -> PyResult<()> {
                self.inner.validate().map_err(crate::map_core_error)
            }

            /// Return an independent copy of this `Params` object.
            fn copy(&self) -> Self {
                self.clone()
            }

            fn __copy__(&self) -> Self {
                self.clone()
            }

            fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
                self.clone()
            }

            fn __getstate__(&self, py: Python<'_>) -> PyResult<String> {
                self.to_json(py, None)
            }

            fn __setstate__(&mut self, py: Python<'_>, state: &str) -> PyResult<()> {
                let parsed: PyParams =
                    Self::from_json(&py.get_type::<PyParams>(), state)?.extract()?;
                self.inner = parsed.inner;
                Ok(())
            }

            /// Total number of concentric boundary ellipses (`2 * n_crowns`).
            #[getter]
            fn n_circles(&self) -> usize {
                self.inner.n_circles()
            }

            /// Return a dict mapping all 33 parameter names to their values.
            fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
                let d = PyDict::new(py);
                $(
                    d.set_item(stringify!($field), self.inner.$field)?;
                )*
                Ok(d)
            }

            /// Serializes this configuration to a JSON string (compatible with `cctag-cli`).
            #[pyo3(signature = (*, indent=2))]
            fn to_json(&self, py: Python<'_>, indent: Option<usize>) -> PyResult<String> {
                let dict = self.to_dict(py)?;
                let json = py.import("json")?;
                let kwargs = PyDict::new(py);
                kwargs.set_item("indent", indent)?;
                json.call_method("dumps", (dict,), Some(&kwargs))?.extract()
            }

            /// Deserializes a `Params` instance from a JSON object string and validates it.
            #[classmethod]
            fn from_json<'py>(
                cls: &Bound<'py, pyo3::types::PyType>,
                json_str: &str,
            ) -> PyResult<Bound<'py, PyAny>> {
                let py = cls.py();
                let json = py.import("json")?;
                let loaded = json
                    .call_method1("loads", (json_str,))
                    .map_err(|e| InvalidParamsError::new_err(format!("invalid params JSON: {e}")))?;
                let kwargs = loaded.cast::<PyDict>().map_err(|_| {
                    InvalidParamsError::new_err(
                        "params JSON must be an object mapping field names to values",
                    )
                })?;
                cls.call((), Some(kwargs)).map_err(|e| {
                    if e.is_instance_of::<InvalidParamsError>(py) {
                        e
                    } else {
                        InvalidParamsError::new_err(format!("invalid params JSON: {e}"))
                    }
                })
            }

            fn __eq__(&self, other: &Self) -> bool {
                self.inner == other.inner
            }

            fn __repr__(&self) -> String {
                let threads = match self.inner.num_threads {
                    Some(n) => n.to_string(),
                    None => "None".to_string(),
                };
                format!(
                    "Params(n_crowns={}, layers={}, num_threads={}, max_concurrent_images={})",
                    self.inner.n_crowns,
                    self.inner.number_of_multires_layers,
                    threads,
                    self.inner.max_concurrent_images,
                )
            }

            // --- Getters & Setters for the 33 fields ---
            $(
                #[getter]
                fn $field(&self) -> $ty {
                    self.inner.$field
                }

                #[setter]
                fn $setter(&mut self, v: $ty) {
                    self.inner.$field = v;
                }
            )*
        }
    };
}

impl_py_params!(
    (canny_thr_low, set_canny_thr_low, f32),
    (canny_thr_high, set_canny_thr_high, f32),
    (dist_search, set_dist_search, usize),
    (thr_gradient_mag_in_vote, set_thr_gradient_mag_in_vote, i32),
    (angle_voting, set_angle_voting, f32),
    (ratio_voting, set_ratio_voting, f32),
    (average_vote_min, set_average_vote_min, f32),
    (
        thr_median_distance_ellipse,
        set_thr_median_distance_ellipse,
        f32
    ),
    (maximum_nb_seeds, set_maximum_nb_seeds, usize),
    (
        maximum_nb_candidates_loop_two,
        set_maximum_nb_candidates_loop_two,
        usize
    ),
    (n_crowns, set_n_crowns, usize),
    (
        min_points_segment_candidate,
        set_min_points_segment_candidate,
        usize
    ),
    (
        min_votes_to_select_candidate,
        set_min_votes_to_select_candidate,
        usize
    ),
    (
        thresh_robust_estimation_of_outer_ellipse,
        set_thresh_robust_estimation_of_outer_ellipse,
        f32
    ),
    (
        ellipse_growing_elliptic_hull_width,
        set_ellipse_growing_elliptic_hull_width,
        f32
    ),
    (
        window_size_on_inner_elliptic_segment,
        set_window_size_on_inner_elliptic_segment,
        usize
    ),
    (
        number_of_multires_layers,
        set_number_of_multires_layers,
        usize
    ),
    (
        number_of_processed_multires_layers,
        set_number_of_processed_multires_layers,
        usize
    ),
    (n_samples_outer_ellipse, set_n_samples_outer_ellipse, usize),
    (num_cuts_in_ident_step, set_num_cuts_in_ident_step, usize),
    (
        num_samples_outer_edge_points_refinement,
        set_num_samples_outer_edge_points_refinement,
        usize
    ),
    (cuts_selection_trials, set_cuts_selection_trials, usize),
    (sample_cut_length, set_sample_cut_length, usize),
    (
        imaged_center_n_grid_sample,
        set_imaged_center_n_grid_sample,
        usize
    ),
    (
        imaged_center_neighbour_size,
        set_imaged_center_neighbour_size,
        f32
    ),
    (min_ident_proba, set_min_ident_proba, f32),
    (use_lm_dif, set_use_lm_dif, bool),
    (
        search_for_another_segment,
        set_search_for_another_segment,
        bool
    ),
    (do_identification, set_do_identification, bool),
    (max_edges, set_max_edges, u32),
    (seed, set_seed, u64),
    (num_threads, set_num_threads, Option<usize>),
    (max_concurrent_images, set_max_concurrent_images, usize),
);

/// Signature database mapping concentric radius ratios to marker IDs.
#[pyclass(name = "MarkerBank", module = "cctag._cctag", from_py_object)]
#[derive(Clone, Debug)]
pub struct PyMarkerBank {
    pub(crate) inner: MarkerBank,
}

#[pymethods]
impl PyMarkerBank {
    #[new]
    #[pyo3(signature = (n_crowns=3))]
    fn new(n_crowns: usize) -> PyResult<Self> {
        let bank = MarkerBank::new(n_crowns).map_err(crate::map_core_error)?;
        Ok(Self { inner: bank })
    }

    /// Load a custom marker bank from a whitespace-separated text file (`2N - 1` ratios/line).
    #[classmethod]
    fn from_file(_cls: &Bound<'_, pyo3::types::PyType>, path: PathBuf) -> PyResult<Self> {
        let file = File::open(path)?;
        let bank = MarkerBank::from_reader(file).map_err(crate::map_core_error)?;
        Ok(Self { inner: bank })
    }

    /// Parse a custom marker bank from an in-memory text string (`2N - 1` ratios/line).
    #[classmethod]
    fn from_text(_cls: &Bound<'_, pyo3::types::PyType>, text: &str) -> PyResult<Self> {
        let bank = MarkerBank::from_reader(text.as_bytes()).map_err(crate::map_core_error)?;
        Ok(Self { inner: bank })
    }

    fn __copy__(&self) -> Self {
        self.clone()
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.clone()
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Return `True` if this bank contains zero signatures.
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Return the radius-ratio signature at 0-based `index`, or `None` if out of range.
    fn signature(&self, index: usize) -> Option<Vec<f32>> {
        self.inner.signature(index).map(|s| s.to_vec())
    }

    /// Match a ratio vector and return a 1-based marker ID (upstream C++ convention).
    fn identify(&self, ratios: Vec<f32>) -> PyResult<usize> {
        self.inner.identify(&ratios).map_err(crate::map_core_error)
    }

    /// Match a ratio vector and return a 0-based marker ID (matches `Marker.id`).
    fn identify_zero_based(&self, ratios: Vec<f32>) -> PyResult<usize> {
        self.inner
            .identify_zero_based(&ratios)
            .map_err(crate::map_core_error)
    }

    fn __repr__(&self) -> String {
        format!("MarkerBank(len={})", self.inner.len())
    }
}
