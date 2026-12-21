//! Python classes `Status`, `Ellipse`, and `Marker`.

use cctag_core::{DetectedMarker, DetectionStatus, Ellipse, Point2};
use numpy::{PyArray1, PyArray2, PyArrayMethods, PyReadonlyArray2, PyUntypedArrayMethods};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::InvalidImageError;

#[pyclass(eq, eq_int, name = "Status", module = "cctag._cctag")]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PyStatus {
    Reliable = 0,
    Unidentified = 1,
    NoSelectedCuts = 2,
    Rejected = 3,
}

impl From<DetectionStatus> for PyStatus {
    fn from(s: DetectionStatus) -> Self {
        match s {
            DetectionStatus::Reliable => Self::Reliable,
            DetectionStatus::Unidentified => Self::Unidentified,
            DetectionStatus::NoSelectedCuts => Self::NoSelectedCuts,
            DetectionStatus::Rejected => Self::Rejected,
            // Conservative fallback for future non-exhaustive DetectionStatus variants so
            // unknown statuses are never mistaken for Reliable detections.
            _ => Self::Rejected,
        }
    }
}

impl From<PyStatus> for DetectionStatus {
    fn from(s: PyStatus) -> Self {
        match s {
            PyStatus::Reliable => Self::Reliable,
            PyStatus::Unidentified => Self::Unidentified,
            PyStatus::NoSelectedCuts => Self::NoSelectedCuts,
            PyStatus::Rejected => Self::Rejected,
        }
    }
}

#[pymethods]
impl PyStatus {
    fn __repr__(&self) -> &'static str {
        match self {
            Self::Reliable => "Status.Reliable",
            Self::Unidentified => "Status.Unidentified",
            Self::NoSelectedCuts => "Status.NoSelectedCuts",
            Self::Rejected => "Status.Rejected",
        }
    }

    fn __str__(&self) -> &'static str {
        match self {
            Self::Reliable => "Reliable",
            Self::Unidentified => "Unidentified",
            Self::NoSelectedCuts => "NoSelectedCuts",
            Self::Rejected => "Rejected",
        }
    }
}

#[pyclass(frozen, eq, name = "Ellipse", module = "cctag._cctag")]
#[derive(Clone, Debug, PartialEq)]
pub struct PyEllipse {
    pub(crate) inner: Ellipse,
}

#[pymethods]
impl PyEllipse {
    #[getter]
    fn center(&self) -> (f32, f32) {
        (self.inner.center.x, self.inner.center.y)
    }

    #[getter]
    fn x(&self) -> f32 {
        self.inner.center.x
    }

    #[getter]
    fn y(&self) -> f32 {
        self.inner.center.y
    }

    #[getter]
    fn a(&self) -> f32 {
        self.inner.a
    }

    #[getter]
    fn b(&self) -> f32 {
        self.inner.b
    }

    #[getter]
    fn angle(&self) -> f32 {
        self.inner.angle
    }

    #[getter]
    fn area(&self) -> f32 {
        self.inner.area()
    }

    #[getter]
    fn eccentricity(&self) -> f32 {
        self.inner.eccentricity()
    }

    #[getter]
    fn bbox(&self) -> (f32, f32, f32, f32) {
        let (min, max) = self.inner.bounding_box();
        (min.x, min.y, max.x, max.y)
    }

    /// Samples `n` float32 points of shape `(N, 2)` uniformly in angular parameter.
    #[pyo3(signature = (n=64))]
    fn sample_points<'py>(&self, py: Python<'py>, n: usize) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let pts = self.inner.sample_points(n);
        let mut flat = Vec::with_capacity(pts.len() * 2);
        for p in &pts {
            flat.push(p.x);
            flat.push(p.y);
        }
        PyArray1::from_vec(py, flat).reshape([pts.len(), 2])
    }

    /// Returns `True` if `(x, y)` lies inside or on the ellipse boundary.
    fn contains(&self, x: f32, y: f32) -> bool {
        self.inner.contains(Point2::new(x, y))
    }

    /// Symmetric float32 conic matrix of shape `(3, 3)` such that `x^T C x = 0` on the contour.
    fn conic<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f32>>> {
        let c = self.inner.conic();
        let flat = vec![
            c[(0, 0)],
            c[(0, 1)],
            c[(0, 2)],
            c[(1, 0)],
            c[(1, 1)],
            c[(1, 2)],
            c[(2, 0)],
            c[(2, 1)],
            c[(2, 2)],
        ];
        PyArray1::from_vec(py, flat).reshape([3, 3])
    }

    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("x", self.inner.center.x)?;
        d.set_item("y", self.inner.center.y)?;
        d.set_item("a", self.inner.a)?;
        d.set_item("b", self.inner.b)?;
        d.set_item("angle", self.inner.angle)?;
        d.set_item("area", self.inner.area())?;
        d.set_item("eccentricity", self.inner.eccentricity())?;
        Ok(d)
    }

    fn __repr__(&self) -> String {
        format!(
            "Ellipse(center=({:.2}, {:.2}), a={:.2}, b={:.2}, angle={:.3})",
            self.inner.center.x, self.inner.center.y, self.inner.a, self.inner.b, self.inner.angle
        )
    }
}

#[pyclass(frozen, eq, name = "Marker", module = "cctag._cctag", from_py_object)]
#[derive(Clone, Debug, PartialEq)]
pub struct PyMarker {
    pub(crate) inner: DetectedMarker,
}

impl From<DetectedMarker> for PyMarker {
    fn from(inner: DetectedMarker) -> Self {
        Self { inner }
    }
}

fn map_points_2d<'py, F>(
    py: Python<'py>,
    points: PyReadonlyArray2<'_, f32>,
    f: F,
) -> PyResult<Bound<'py, PyArray2<f32>>>
where
    F: Fn(Point2) -> Option<Point2>,
{
    let shape = points.shape();
    if shape[1] != 2 {
        return Err(InvalidImageError::new_err(format!(
            "expected shape (N, 2), got ({}, {})",
            shape[0], shape[1]
        )));
    }
    let view = points.as_array();
    let n = shape[0];
    let mut flat = Vec::with_capacity(n * 2);
    for i in 0..n {
        let p = Point2::new(view[[i, 0]], view[[i, 1]]);
        match f(p) {
            Some(mapped) => {
                flat.push(mapped.x);
                flat.push(mapped.y);
            }
            None => {
                flat.push(f32::NAN);
                flat.push(f32::NAN);
            }
        }
    }
    PyArray1::from_vec(py, flat).reshape([n, 2])
}

#[pymethods]
impl PyMarker {
    #[getter]
    fn id(&self) -> Option<usize> {
        self.inner.id
    }

    #[getter]
    fn center(&self) -> (f32, f32) {
        (self.inner.center.x, self.inner.center.y)
    }

    #[getter]
    fn x(&self) -> f32 {
        self.inner.center.x
    }

    #[getter]
    fn y(&self) -> f32 {
        self.inner.center.y
    }

    #[getter]
    fn ellipses(&self) -> Vec<PyEllipse> {
        self.inner
            .ellipses
            .iter()
            .copied()
            .map(|e| PyEllipse { inner: e })
            .collect()
    }

    #[getter]
    fn outer_ellipse(&self) -> Option<PyEllipse> {
        self.inner
            .outer_ellipse()
            .copied()
            .map(|e| PyEllipse { inner: e })
    }

    #[getter]
    fn inner_ellipse(&self) -> Option<PyEllipse> {
        self.inner
            .inner_ellipse()
            .copied()
            .map(|e| PyEllipse { inner: e })
    }

    /// Image-to-marker-plane homography, C-contiguous float32 array of shape `(3, 3)`.
    #[getter]
    fn homography<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyArray2<f32>>> {
        PyArray1::from_slice(py, &self.inner.homography).reshape([3, 3])
    }

    #[getter]
    fn pyramid_level(&self) -> usize {
        self.inner.pyramid_level
    }

    #[getter]
    fn scale(&self) -> f32 {
        self.inner.scale
    }

    #[getter]
    fn quality(&self) -> f32 {
        self.inner.quality
    }

    #[getter]
    fn status(&self) -> PyStatus {
        PyStatus::from(self.inner.status)
    }

    #[getter]
    fn is_reliable(&self) -> bool {
        self.inner.is_reliable()
    }

    #[getter]
    fn bbox(&self) -> Option<(f32, f32, f32, f32)> {
        self.inner
            .bounding_box()
            .map(|(min, max)| (min.x, min.y, max.x, max.y))
    }

    /// Corners of the circumscribed square `[-1, 1]^2` projected into the image, shape `(4, 2)` float32.
    fn quad_corners<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyArray2<f32>>>> {
        let Some(corners) = self.inner.quad_corners() else {
            return Ok(None);
        };
        let flat = vec![
            corners[0].x,
            corners[0].y,
            corners[1].x,
            corners[1].y,
            corners[2].x,
            corners[2].y,
            corners[3].x,
            corners[3].y,
        ];
        Ok(Some(PyArray1::from_vec(py, flat).reshape([4, 2])?))
    }

    /// Projects an image point `(x, y)` into the normalized marker plane.
    fn image_to_plane(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.inner
            .image_to_plane(Point2::new(x, y))
            .map(|p| (p.x, p.y))
    }

    /// Projects a batch of float32 points `(N, 2)` from the image to the marker plane.
    fn image_to_plane_many<'py>(
        &self,
        py: Python<'py>,
        points: PyReadonlyArray2<'_, f32>,
    ) -> PyResult<Bound<'py, PyArray2<f32>>> {
        map_points_2d(py, points, |p| self.inner.image_to_plane(p))
    }

    /// Projects a point `(x, y)` from the marker plane back to image coordinates.
    fn plane_to_image(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.inner
            .plane_to_image(Point2::new(x, y))
            .map(|p| (p.x, p.y))
    }

    /// Projects a batch of float32 points `(N, 2)` from the marker plane back to the image.
    fn plane_to_image_many<'py>(
        &self,
        py: Python<'py>,
        points: PyReadonlyArray2<'_, f32>,
    ) -> PyResult<Bound<'py, PyArray2<f32>>> {
        map_points_2d(py, points, |p| self.inner.plane_to_image(p))
    }

    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("id", self.inner.id)?;
        d.set_item("x", self.inner.center.x)?;
        d.set_item("y", self.inner.center.y)?;
        d.set_item("quality", self.inner.quality)?;
        d.set_item("status", PyStatus::from(self.inner.status).__str__())?;
        d.set_item("is_reliable", self.inner.is_reliable())?;
        d.set_item("pyramid_level", self.inner.pyramid_level)?;
        d.set_item("scale", self.inner.scale)?;
        if let Some(outer) = self.inner.outer_ellipse() {
            d.set_item("outer_a", outer.a)?;
            d.set_item("outer_b", outer.b)?;
            d.set_item("outer_angle", outer.angle)?;
        }
        d.set_item("homography", self.homography(py)?)?;
        Ok(d)
    }

    fn __repr__(&self) -> String {
        let id_str = match self.inner.id {
            Some(id) => id.to_string(),
            None => "None".to_string(),
        };
        format!(
            "Marker(id={}, center=({:.2}, {:.2}), quality={:.3}, status={})",
            id_str,
            self.inner.center.x,
            self.inner.center.y,
            self.inner.quality,
            PyStatus::from(self.inner.status).__str__()
        )
    }
}
