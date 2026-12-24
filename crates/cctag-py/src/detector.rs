//! Reusable detector (`Detector`) that releases the GIL for all compute-heavy calls.

use std::path::PathBuf;

use cctag_core::{detect_batch_with_bank, detect_with_bank, MarkerBank, Params};
use image::GrayImage;
use numpy::{PyReadonlyArray2, PyReadonlyArray3};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::image_io::{gray_from_array2, gray_from_array3, gray_from_pyany, ColorOrder};
use crate::marker::PyMarker;
use crate::params::{PyMarkerBank, PyParams};
use crate::InvalidImageError;

/// Low-level native detector exposed by `cctag._cctag` (releases the GIL during detection).
///
/// Prefer the higher-level `cctag.Detector` wrapper for general Python usage.
#[pyclass(name = "Detector", module = "cctag._cctag")]
#[derive(Clone, Debug)]
pub struct PyDetector {
    params: Params,
    bank: MarkerBank,
}

fn load_gray_file(path: &std::path::Path) -> PyResult<GrayImage> {
    let img = image::open(path).map_err(|e| match e {
        image::ImageError::IoError(io_err) => PyErr::from(io_err),
        other => {
            InvalidImageError::new_err(format!("failed to load '{}': {other}", path.display()))
        }
    })?;
    Ok(img.to_luma8())
}

fn load_gray_bytes(data: &[u8]) -> PyResult<GrayImage> {
    let img = image::load_from_memory(data)
        .map_err(|e| InvalidImageError::new_err(format!("failed to decode image bytes: {e}")))?;
    Ok(img.to_luma8())
}

fn run_chunked_batch<T, F>(
    items: Vec<T>,
    params: &Params,
    bank: &MarkerBank,
    skip_errors: bool,
    loader: F,
) -> PyResult<Vec<Vec<cctag_core::DetectedMarker>>>
where
    F: Fn(&T) -> PyResult<GrayImage>,
{
    let chunk_size = if params.num_threads == Some(1) {
        1
    } else {
        params.max_concurrent_images.max(1)
    };
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(chunk_size) {
        let mut loaded: Vec<Option<GrayImage>> = Vec::with_capacity(chunk.len());
        let mut valid_indices: Vec<usize> = Vec::with_capacity(chunk.len());
        for (idx, item) in chunk.iter().enumerate() {
            match loader(item) {
                Ok(gray) => {
                    valid_indices.push(idx);
                    loaded.push(Some(gray));
                }
                Err(_) if skip_errors => {
                    loaded.push(None);
                }
                Err(e) => return Err(e),
            }
        }
        let mut chunk_out: Vec<Vec<cctag_core::DetectedMarker>> =
            (0..chunk.len()).map(|_| Vec::new()).collect();
        if !valid_indices.is_empty() {
            let refs: Vec<&GrayImage> = valid_indices
                .iter()
                .filter_map(|&idx| loaded[idx].as_ref())
                .collect();
            let raw = detect_batch_with_bank(&refs, params, bank).map_err(crate::map_core_error)?;
            for (slot, result) in valid_indices.into_iter().zip(raw) {
                match result {
                    Ok(markers) => chunk_out[slot] = markers,
                    Err(_) if skip_errors => chunk_out[slot] = Vec::new(),
                    Err(e) => return Err(crate::map_core_error(e)),
                }
            }
        }
        out.extend(chunk_out);
    }
    Ok(out)
}

#[pymethods]
impl PyDetector {
    #[new]
    #[pyo3(signature = (params=None, bank=None))]
    fn new(params: Option<PyParams>, bank: Option<PyMarkerBank>) -> PyResult<Self> {
        let params = params.map(|p| p.inner).unwrap_or_default();
        params.validate().map_err(crate::map_core_error)?;
        let bank = match bank {
            Some(b) => b.inner,
            None => MarkerBank::new(params.n_crowns).map_err(crate::map_core_error)?,
        };
        Ok(Self { params, bank })
    }

    /// Copy of the validated detection parameters.
    #[getter]
    fn params(&self) -> PyParams {
        PyParams {
            inner: self.params.clone(),
        }
    }

    /// Copy of the active marker identification bank.
    #[getter]
    fn bank(&self) -> PyMarkerBank {
        PyMarkerBank {
            inner: self.bank.clone(),
        }
    }

    /// Load an image file from disk and detect markers (GIL released).
    fn detect_file(&self, py: Python<'_>, path: PathBuf) -> PyResult<Vec<PyMarker>> {
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py.detach(move || {
            let gray = load_gray_file(&path)?;
            detect_with_bank(&gray, &params, &bank).map_err(crate::map_core_error)
        })?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    /// Decode encoded image bytes in memory and detect markers (GIL released).
    fn detect_bytes(&self, py: Python<'_>, data: &Bound<'_, PyBytes>) -> PyResult<Vec<PyMarker>> {
        let owned = data.as_bytes().to_vec();
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py.detach(move || {
            let gray = load_gray_bytes(&owned)?;
            detect_with_bank(&gray, &params, &bank).map_err(crate::map_core_error)
        })?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    /// Detect markers from a 2-D grayscale `uint8` NumPy array (GIL released).
    fn detect_array2(
        &self,
        py: Python<'_>,
        array: PyReadonlyArray2<'_, u8>,
    ) -> PyResult<Vec<PyMarker>> {
        let gray = gray_from_array2(array)?;
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py
            .detach(move || detect_with_bank(&gray, &params, &bank))
            .map_err(crate::map_core_error)?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    /// Detect markers from a 3-D `uint8` NumPy array with 1, 3, or 4 channels (GIL released).
    #[pyo3(signature = (array, color_order="rgb"))]
    fn detect_array3(
        &self,
        py: Python<'_>,
        array: PyReadonlyArray3<'_, u8>,
        color_order: &str,
    ) -> PyResult<Vec<PyMarker>> {
        let order = ColorOrder::parse(color_order)?;
        let gray = gray_from_array3(array, order)?;
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py
            .detach(move || detect_with_bank(&gray, &params, &bank))
            .map_err(crate::map_core_error)?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    /// Detect markers across a batch of image paths in parallel chunks (GIL released).
    #[pyo3(signature = (paths, *, skip_errors=false))]
    fn detect_batch_files(
        &self,
        py: Python<'_>,
        paths: Vec<PathBuf>,
        skip_errors: bool,
    ) -> PyResult<Vec<Vec<PyMarker>>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let params = self.params.clone();
        let bank = self.bank.clone();
        let results = py.detach(move || {
            run_chunked_batch(paths, &params, &bank, skip_errors, |p| load_gray_file(p))
        })?;
        Ok(results
            .into_iter()
            .map(|v| v.into_iter().map(PyMarker::from).collect())
            .collect())
    }

    /// Detect markers across a batch of encoded byte buffers in parallel chunks (GIL released).
    #[pyo3(signature = (buffers, *, skip_errors=false))]
    fn detect_batch_bytes(
        &self,
        py: Python<'_>,
        buffers: Vec<Bound<'_, PyBytes>>,
        skip_errors: bool,
    ) -> PyResult<Vec<Vec<PyMarker>>> {
        if buffers.is_empty() {
            return Ok(Vec::new());
        }
        let chunk_size = if self.params.num_threads == Some(1) {
            1
        } else {
            self.params.max_concurrent_images.max(1)
        };
        let params = self.params.clone();
        let bank = self.bank.clone();
        let mut out: Vec<Vec<PyMarker>> = Vec::with_capacity(buffers.len());
        for chunk in buffers.chunks(chunk_size) {
            let raw_buffers: Vec<Vec<u8>> = chunk.iter().map(|b| b.as_bytes().to_vec()).collect();
            let params_c = params.clone();
            let bank_c = bank.clone();
            let chunk_res = py.detach(move || {
                run_chunked_batch(raw_buffers, &params_c, &bank_c, skip_errors, |buf| {
                    load_gray_bytes(buf)
                })
            })?;
            out.extend(
                chunk_res
                    .into_iter()
                    .map(|v| v.into_iter().map(PyMarker::from).collect()),
            );
        }
        Ok(out)
    }

    /// Detect markers across a batch of NumPy arrays in parallel chunks (GIL released).
    #[pyo3(signature = (images, color_order="rgb", *, skip_errors=false))]
    fn detect_batch_arrays(
        &self,
        py: Python<'_>,
        images: Vec<Bound<'_, PyAny>>,
        color_order: &str,
        skip_errors: bool,
    ) -> PyResult<Vec<Vec<PyMarker>>> {
        if images.is_empty() {
            return Ok(Vec::new());
        }
        let order = ColorOrder::parse(color_order)?;
        let chunk_size = if self.params.num_threads == Some(1) {
            1
        } else {
            self.params.max_concurrent_images.max(1)
        };
        let params = self.params.clone();
        let bank = self.bank.clone();
        let mut out: Vec<Vec<PyMarker>> = Vec::with_capacity(images.len());
        for chunk in images.chunks(chunk_size) {
            let mut loaded: Vec<Option<GrayImage>> = Vec::with_capacity(chunk.len());
            let mut valid_indices: Vec<usize> = Vec::with_capacity(chunk.len());
            for (idx, obj) in chunk.iter().enumerate() {
                match gray_from_pyany(obj, order) {
                    Ok(gray) => {
                        valid_indices.push(idx);
                        loaded.push(Some(gray));
                    }
                    Err(_) if skip_errors => {
                        loaded.push(None);
                    }
                    Err(e) => return Err(e),
                }
            }
            let chunk_len = chunk.len();
            let params_c = params.clone();
            let bank_c = bank.clone();
            let chunk_res =
                py.detach(move || -> PyResult<Vec<Vec<cctag_core::DetectedMarker>>> {
                    let mut chunk_out: Vec<Vec<cctag_core::DetectedMarker>> =
                        (0..chunk_len).map(|_| Vec::new()).collect();
                    if !valid_indices.is_empty() {
                        let refs: Vec<&GrayImage> = valid_indices
                            .iter()
                            .filter_map(|&idx| loaded[idx].as_ref())
                            .collect();
                        let raw = detect_batch_with_bank(&refs, &params_c, &bank_c)
                            .map_err(crate::map_core_error)?;
                        for (slot, result) in valid_indices.into_iter().zip(raw) {
                            match result {
                                Ok(markers) => chunk_out[slot] = markers,
                                Err(_) if skip_errors => chunk_out[slot] = Vec::new(),
                                Err(e) => return Err(crate::map_core_error(e)),
                            }
                        }
                    }
                    Ok(chunk_out)
                })?;
            out.extend(
                chunk_res
                    .into_iter()
                    .map(|v| v.into_iter().map(PyMarker::from).collect()),
            );
        }
        Ok(out)
    }

    fn __repr__(&self) -> String {
        let threads = match self.params.num_threads {
            Some(n) => n.to_string(),
            None => "None".to_string(),
        };
        format!(
            "Detector(n_crowns={}, bank_len={}, num_threads={})",
            self.params.n_crowns,
            self.bank.len(),
            threads
        )
    }
}
