//! PyO3 exposure of `Params` (33 parameters + presets) and `MarkerBank`.

use std::fs::File;
use std::path::PathBuf;

use cctag_core::{MarkerBank, Params};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::InvalidParamsError;

#[pyclass(name = "Params", module = "cctag._cctag", from_py_object)]
#[derive(Clone, Debug, PartialEq)]
pub struct PyParams {
    pub(crate) inner: Params,
}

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

    #[classmethod]
    fn three_crowns(_cls: &Bound<'_, pyo3::types::PyType>) -> Self {
        Self {
            inner: Params::three_crowns(),
        }
    }

    #[classmethod]
    fn four_crowns(_cls: &Bound<'_, pyo3::types::PyType>) -> Self {
        Self {
            inner: Params::four_crowns(),
        }
    }

    #[classmethod]
    #[pyo3(signature = (n_crowns=3))]
    fn for_large_markers(_cls: &Bound<'_, pyo3::types::PyType>, n_crowns: usize) -> PyResult<Self> {
        let p = Params::for_large_markers(n_crowns);
        p.validate().map_err(crate::map_core_error)?;
        Ok(Self { inner: p })
    }

    #[classmethod]
    #[pyo3(signature = (n_crowns=3))]
    fn for_low_contrast(_cls: &Bound<'_, pyo3::types::PyType>, n_crowns: usize) -> PyResult<Self> {
        let p = Params::for_low_contrast(n_crowns);
        p.validate().map_err(crate::map_core_error)?;
        Ok(Self { inner: p })
    }

    #[classmethod]
    #[pyo3(signature = (n_crowns=3))]
    fn low_memory(_cls: &Bound<'_, pyo3::types::PyType>, n_crowns: usize) -> PyResult<Self> {
        let p = Params::low_memory(n_crowns);
        p.validate().map_err(crate::map_core_error)?;
        Ok(Self { inner: p })
    }

    #[classmethod]
    #[pyo3(signature = (n_crowns=3))]
    fn localize_only(_cls: &Bound<'_, pyo3::types::PyType>, n_crowns: usize) -> PyResult<Self> {
        let p = Params::localize_only(n_crowns);
        p.validate().map_err(crate::map_core_error)?;
        Ok(Self { inner: p })
    }

    // --- Methods ---

    fn validate(&self) -> PyResult<()> {
        self.inner.validate().map_err(crate::map_core_error)
    }

    fn copy(&self) -> Self {
        self.clone()
    }

    #[getter]
    fn n_circles(&self) -> usize {
        self.inner.n_circles()
    }

    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let p = &self.inner;
        let d = PyDict::new(py);
        d.set_item("canny_thr_low", p.canny_thr_low)?;
        d.set_item("canny_thr_high", p.canny_thr_high)?;
        d.set_item("dist_search", p.dist_search)?;
        d.set_item("thr_gradient_mag_in_vote", p.thr_gradient_mag_in_vote)?;
        d.set_item("angle_voting", p.angle_voting)?;
        d.set_item("ratio_voting", p.ratio_voting)?;
        d.set_item("average_vote_min", p.average_vote_min)?;
        d.set_item("thr_median_distance_ellipse", p.thr_median_distance_ellipse)?;
        d.set_item("maximum_nb_seeds", p.maximum_nb_seeds)?;
        d.set_item(
            "maximum_nb_candidates_loop_two",
            p.maximum_nb_candidates_loop_two,
        )?;
        d.set_item("n_crowns", p.n_crowns)?;
        d.set_item(
            "min_points_segment_candidate",
            p.min_points_segment_candidate,
        )?;
        d.set_item(
            "min_votes_to_select_candidate",
            p.min_votes_to_select_candidate,
        )?;
        d.set_item(
            "thresh_robust_estimation_of_outer_ellipse",
            p.thresh_robust_estimation_of_outer_ellipse,
        )?;
        d.set_item(
            "ellipse_growing_elliptic_hull_width",
            p.ellipse_growing_elliptic_hull_width,
        )?;
        d.set_item(
            "window_size_on_inner_elliptic_segment",
            p.window_size_on_inner_elliptic_segment,
        )?;
        d.set_item("number_of_multires_layers", p.number_of_multires_layers)?;
        d.set_item(
            "number_of_processed_multires_layers",
            p.number_of_processed_multires_layers,
        )?;
        d.set_item("n_samples_outer_ellipse", p.n_samples_outer_ellipse)?;
        d.set_item("num_cuts_in_ident_step", p.num_cuts_in_ident_step)?;
        d.set_item(
            "num_samples_outer_edge_points_refinement",
            p.num_samples_outer_edge_points_refinement,
        )?;
        d.set_item("cuts_selection_trials", p.cuts_selection_trials)?;
        d.set_item("sample_cut_length", p.sample_cut_length)?;
        d.set_item("imaged_center_n_grid_sample", p.imaged_center_n_grid_sample)?;
        d.set_item(
            "imaged_center_neighbour_size",
            p.imaged_center_neighbour_size,
        )?;
        d.set_item("min_ident_proba", p.min_ident_proba)?;
        d.set_item("use_lm_dif", p.use_lm_dif)?;
        d.set_item("search_for_another_segment", p.search_for_another_segment)?;
        d.set_item("do_identification", p.do_identification)?;
        d.set_item("max_edges", p.max_edges)?;
        d.set_item("seed", p.seed)?;
        d.set_item("num_threads", p.num_threads)?;
        d.set_item("max_concurrent_images", p.max_concurrent_images)?;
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

    #[getter]
    fn canny_thr_low(&self) -> f32 {
        self.inner.canny_thr_low
    }
    #[setter]
    fn set_canny_thr_low(&mut self, v: f32) {
        self.inner.canny_thr_low = v;
    }

    #[getter]
    fn canny_thr_high(&self) -> f32 {
        self.inner.canny_thr_high
    }
    #[setter]
    fn set_canny_thr_high(&mut self, v: f32) {
        self.inner.canny_thr_high = v;
    }

    #[getter]
    fn dist_search(&self) -> usize {
        self.inner.dist_search
    }
    #[setter]
    fn set_dist_search(&mut self, v: usize) {
        self.inner.dist_search = v;
    }

    #[getter]
    fn thr_gradient_mag_in_vote(&self) -> i32 {
        self.inner.thr_gradient_mag_in_vote
    }
    #[setter]
    fn set_thr_gradient_mag_in_vote(&mut self, v: i32) {
        self.inner.thr_gradient_mag_in_vote = v;
    }

    #[getter]
    fn angle_voting(&self) -> f32 {
        self.inner.angle_voting
    }
    #[setter]
    fn set_angle_voting(&mut self, v: f32) {
        self.inner.angle_voting = v;
    }

    #[getter]
    fn ratio_voting(&self) -> f32 {
        self.inner.ratio_voting
    }
    #[setter]
    fn set_ratio_voting(&mut self, v: f32) {
        self.inner.ratio_voting = v;
    }

    #[getter]
    fn average_vote_min(&self) -> f32 {
        self.inner.average_vote_min
    }
    #[setter]
    fn set_average_vote_min(&mut self, v: f32) {
        self.inner.average_vote_min = v;
    }

    #[getter]
    fn thr_median_distance_ellipse(&self) -> f32 {
        self.inner.thr_median_distance_ellipse
    }
    #[setter]
    fn set_thr_median_distance_ellipse(&mut self, v: f32) {
        self.inner.thr_median_distance_ellipse = v;
    }

    #[getter]
    fn maximum_nb_seeds(&self) -> usize {
        self.inner.maximum_nb_seeds
    }
    #[setter]
    fn set_maximum_nb_seeds(&mut self, v: usize) {
        self.inner.maximum_nb_seeds = v;
    }

    #[getter]
    fn maximum_nb_candidates_loop_two(&self) -> usize {
        self.inner.maximum_nb_candidates_loop_two
    }
    #[setter]
    fn set_maximum_nb_candidates_loop_two(&mut self, v: usize) {
        self.inner.maximum_nb_candidates_loop_two = v;
    }

    #[getter]
    fn n_crowns(&self) -> usize {
        self.inner.n_crowns
    }
    #[setter]
    fn set_n_crowns(&mut self, v: usize) {
        self.inner.n_crowns = v;
    }

    #[getter]
    fn min_points_segment_candidate(&self) -> usize {
        self.inner.min_points_segment_candidate
    }
    #[setter]
    fn set_min_points_segment_candidate(&mut self, v: usize) {
        self.inner.min_points_segment_candidate = v;
    }

    #[getter]
    fn min_votes_to_select_candidate(&self) -> usize {
        self.inner.min_votes_to_select_candidate
    }
    #[setter]
    fn set_min_votes_to_select_candidate(&mut self, v: usize) {
        self.inner.min_votes_to_select_candidate = v;
    }

    #[getter]
    fn thresh_robust_estimation_of_outer_ellipse(&self) -> f32 {
        self.inner.thresh_robust_estimation_of_outer_ellipse
    }
    #[setter]
    fn set_thresh_robust_estimation_of_outer_ellipse(&mut self, v: f32) {
        self.inner.thresh_robust_estimation_of_outer_ellipse = v;
    }

    #[getter]
    fn ellipse_growing_elliptic_hull_width(&self) -> f32 {
        self.inner.ellipse_growing_elliptic_hull_width
    }
    #[setter]
    fn set_ellipse_growing_elliptic_hull_width(&mut self, v: f32) {
        self.inner.ellipse_growing_elliptic_hull_width = v;
    }

    #[getter]
    fn window_size_on_inner_elliptic_segment(&self) -> usize {
        self.inner.window_size_on_inner_elliptic_segment
    }
    #[setter]
    fn set_window_size_on_inner_elliptic_segment(&mut self, v: usize) {
        self.inner.window_size_on_inner_elliptic_segment = v;
    }

    #[getter]
    fn number_of_multires_layers(&self) -> usize {
        self.inner.number_of_multires_layers
    }
    #[setter]
    fn set_number_of_multires_layers(&mut self, v: usize) {
        self.inner.number_of_multires_layers = v;
    }

    #[getter]
    fn number_of_processed_multires_layers(&self) -> usize {
        self.inner.number_of_processed_multires_layers
    }
    #[setter]
    fn set_number_of_processed_multires_layers(&mut self, v: usize) {
        self.inner.number_of_processed_multires_layers = v;
    }

    #[getter]
    fn n_samples_outer_ellipse(&self) -> usize {
        self.inner.n_samples_outer_ellipse
    }
    #[setter]
    fn set_n_samples_outer_ellipse(&mut self, v: usize) {
        self.inner.n_samples_outer_ellipse = v;
    }

    #[getter]
    fn num_cuts_in_ident_step(&self) -> usize {
        self.inner.num_cuts_in_ident_step
    }
    #[setter]
    fn set_num_cuts_in_ident_step(&mut self, v: usize) {
        self.inner.num_cuts_in_ident_step = v;
    }

    #[getter]
    fn num_samples_outer_edge_points_refinement(&self) -> usize {
        self.inner.num_samples_outer_edge_points_refinement
    }
    #[setter]
    fn set_num_samples_outer_edge_points_refinement(&mut self, v: usize) {
        self.inner.num_samples_outer_edge_points_refinement = v;
    }

    #[getter]
    fn cuts_selection_trials(&self) -> usize {
        self.inner.cuts_selection_trials
    }
    #[setter]
    fn set_cuts_selection_trials(&mut self, v: usize) {
        self.inner.cuts_selection_trials = v;
    }

    #[getter]
    fn sample_cut_length(&self) -> usize {
        self.inner.sample_cut_length
    }
    #[setter]
    fn set_sample_cut_length(&mut self, v: usize) {
        self.inner.sample_cut_length = v;
    }

    #[getter]
    fn imaged_center_n_grid_sample(&self) -> usize {
        self.inner.imaged_center_n_grid_sample
    }
    #[setter]
    fn set_imaged_center_n_grid_sample(&mut self, v: usize) {
        self.inner.imaged_center_n_grid_sample = v;
    }

    #[getter]
    fn imaged_center_neighbour_size(&self) -> f32 {
        self.inner.imaged_center_neighbour_size
    }
    #[setter]
    fn set_imaged_center_neighbour_size(&mut self, v: f32) {
        self.inner.imaged_center_neighbour_size = v;
    }

    #[getter]
    fn min_ident_proba(&self) -> f32 {
        self.inner.min_ident_proba
    }
    #[setter]
    fn set_min_ident_proba(&mut self, v: f32) {
        self.inner.min_ident_proba = v;
    }

    #[getter]
    fn use_lm_dif(&self) -> bool {
        self.inner.use_lm_dif
    }
    #[setter]
    fn set_use_lm_dif(&mut self, v: bool) {
        self.inner.use_lm_dif = v;
    }

    #[getter]
    fn search_for_another_segment(&self) -> bool {
        self.inner.search_for_another_segment
    }
    #[setter]
    fn set_search_for_another_segment(&mut self, v: bool) {
        self.inner.search_for_another_segment = v;
    }

    #[getter]
    fn do_identification(&self) -> bool {
        self.inner.do_identification
    }
    #[setter]
    fn set_do_identification(&mut self, v: bool) {
        self.inner.do_identification = v;
    }

    #[getter]
    fn max_edges(&self) -> u32 {
        self.inner.max_edges
    }
    #[setter]
    fn set_max_edges(&mut self, v: u32) {
        self.inner.max_edges = v;
    }

    #[getter]
    fn seed(&self) -> u64 {
        self.inner.seed
    }
    #[setter]
    fn set_seed(&mut self, v: u64) {
        self.inner.seed = v;
    }

    #[getter]
    fn num_threads(&self) -> Option<usize> {
        self.inner.num_threads
    }
    #[setter]
    fn set_num_threads(&mut self, v: Option<usize>) {
        self.inner.num_threads = v;
    }

    #[getter]
    fn max_concurrent_images(&self) -> usize {
        self.inner.max_concurrent_images
    }
    #[setter]
    fn set_max_concurrent_images(&mut self, v: usize) {
        self.inner.max_concurrent_images = v;
    }
}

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

    #[classmethod]
    fn from_file(_cls: &Bound<'_, pyo3::types::PyType>, path: PathBuf) -> PyResult<Self> {
        let file = File::open(path)?;
        let bank = MarkerBank::from_reader(file).map_err(crate::map_core_error)?;
        Ok(Self { inner: bank })
    }

    #[classmethod]
    fn from_text(_cls: &Bound<'_, pyo3::types::PyType>, text: &str) -> PyResult<Self> {
        let bank = MarkerBank::from_reader(text.as_bytes()).map_err(crate::map_core_error)?;
        Ok(Self { inner: bank })
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }

    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    fn signature(&self, index: usize) -> Option<Vec<f32>> {
        self.inner.signature(index).map(|s| s.to_vec())
    }

    fn identify(&self, ratios: Vec<f32>) -> PyResult<usize> {
        self.inner.identify(&ratios).map_err(crate::map_core_error)
    }

    fn identify_zero_based(&self, ratios: Vec<f32>) -> PyResult<usize> {
        self.inner
            .identify_zero_based(&ratios)
            .map_err(crate::map_core_error)
    }

    fn __repr__(&self) -> String {
        format!("MarkerBank(len={})", self.inner.len())
    }
}
