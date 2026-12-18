//! Détecteur réutilisable (`Detector`) avec libération du GIL sur tous les appels de calcul.

use std::path::PathBuf;

use cctag_core::{detect_batch_with_bank, detect_with_bank, MarkerBank, Params};
use image::GrayImage;
use numpy::{PyReadonlyArray2, PyReadonlyArray3};
use pyo3::prelude::*;

use crate::image_io::{gray_from_array2, gray_from_array3, gray_from_pyany, ColorOrder};
use crate::marker::PyMarker;
use crate::params::{PyMarkerBank, PyParams};
use crate::InvalidImageError;

#[pyclass(name = "Detector", module = "cctag._cctag")]
#[derive(Clone, Debug)]
pub struct PyDetector {
    params: Params,
    bank: MarkerBank,
}

fn load_gray_file(path: &std::path::Path) -> PyResult<GrayImage> {
    let img = image::open(path).map_err(|e| {
        InvalidImageError::new_err(format!("impossible de charger '{}': {e}", path.display()))
    })?;
    Ok(img.to_luma8())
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

    #[getter]
    fn params(&self) -> PyParams {
        PyParams {
            inner: self.params.clone(),
        }
    }

    #[getter]
    fn bank(&self) -> PyMarkerBank {
        PyMarkerBank {
            inner: self.bank.clone(),
        }
    }

    fn detect_file(&self, py: Python<'_>, path: PathBuf) -> PyResult<Vec<PyMarker>> {
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py.allow_threads(move || {
            let gray = load_gray_file(&path)?;
            detect_with_bank(&gray, &params, &bank).map_err(crate::map_core_error)
        })?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    fn detect_array2(
        &self,
        py: Python<'_>,
        array: PyReadonlyArray2<'_, u8>,
    ) -> PyResult<Vec<PyMarker>> {
        let gray = gray_from_array2(array)?;
        let params = self.params.clone();
        let bank = self.bank.clone();
        let markers = py
            .allow_threads(move || detect_with_bank(&gray, &params, &bank))
            .map_err(crate::map_core_error)?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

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
            .allow_threads(move || detect_with_bank(&gray, &params, &bank))
            .map_err(crate::map_core_error)?;
        Ok(markers.into_iter().map(PyMarker::from).collect())
    }

    fn detect_batch_files(
        &self,
        py: Python<'_>,
        paths: Vec<PathBuf>,
    ) -> PyResult<Vec<Vec<PyMarker>>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let params = self.params.clone();
        let bank = self.bank.clone();
        let chunk_size = if params.num_threads == Some(1) {
            1
        } else {
            params.max_concurrent_images.max(1)
        };
        let results =
            py.allow_threads(move || -> PyResult<Vec<Vec<cctag_core::DetectedMarker>>> {
                let mut out = Vec::with_capacity(paths.len());
                for chunk in paths.chunks(chunk_size) {
                    let mut grays = Vec::with_capacity(chunk.len());
                    for path in chunk {
                        grays.push(load_gray_file(path)?);
                    }
                    let refs: Vec<&GrayImage> = grays.iter().collect();
                    let raw = detect_batch_with_bank(&refs, &params, &bank)
                        .map_err(crate::map_core_error)?;
                    for item in raw {
                        out.push(item.map_err(crate::map_core_error)?);
                    }
                }
                Ok(out)
            })?;
        Ok(results
            .into_iter()
            .map(|v| v.into_iter().map(PyMarker::from).collect())
            .collect())
    }

    #[pyo3(signature = (images, color_order="rgb"))]
    fn detect_batch_arrays(
        &self,
        py: Python<'_>,
        images: Vec<Bound<'_, PyAny>>,
        color_order: &str,
    ) -> PyResult<Vec<Vec<PyMarker>>> {
        let order = ColorOrder::parse(color_order)?;
        let mut grays = Vec::with_capacity(images.len());
        for obj in &images {
            grays.push(gray_from_pyany(obj, order)?);
        }
        let params = self.params.clone();
        let bank = self.bank.clone();
        let results =
            py.allow_threads(move || -> PyResult<Vec<Vec<cctag_core::DetectedMarker>>> {
                let refs: Vec<&GrayImage> = grays.iter().collect();
                let raw =
                    detect_batch_with_bank(&refs, &params, &bank).map_err(crate::map_core_error)?;
                raw.into_iter()
                    .map(|r| r.map_err(crate::map_core_error))
                    .collect()
            })?;
        Ok(results
            .into_iter()
            .map(|v| v.into_iter().map(PyMarker::from).collect())
            .collect())
    }

    fn __repr__(&self) -> String {
        format!(
            "Detector(n_crowns={}, bank_len={}, num_threads={:?})",
            self.params.n_crowns,
            self.bank.len(),
            self.params.num_threads
        )
    }
}
