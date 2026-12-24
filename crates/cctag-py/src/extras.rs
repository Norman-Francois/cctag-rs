//! Color/BGR overlay rendering and PNG/SVG/PDF target generation.

use std::path::PathBuf;

use cctag_core::overlay::{draw_markers_raw, render_overlay, OverlayStyle};
use cctag_core::{
    render_marker_gray_with_cross, render_marker_sheet_pdf, render_marker_svg_with_cross,
    DetectedMarker, PaperSize, PdfSheetOptions,
};
use numpy::{
    PyArray1, PyArray2, PyArray3, PyArrayMethods, PyReadonlyArray2, PyReadonlyArray3,
    PyUntypedArrayMethods,
};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::image_io::ColorOrder;
use crate::marker::PyMarker;
use crate::InvalidImageError;
use crate::InvalidParamsError;

/// Visual styling options for `draw_overlay` and `DetectionResult.draw`.
///
/// Colors are 3-tuples `(c0, c1, c2)` interpreted in the requested `color_order` (`"rgb"` or `"bgr"`).
#[pyclass(name = "OverlayStyle", module = "cctag._cctag", from_py_object)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PyOverlayStyle {
    pub(crate) inner: OverlayStyle,
}

#[pymethods]
impl PyOverlayStyle {
    #[allow(clippy::too_many_arguments)]
    #[new]
    #[pyo3(signature = (
        *,
        reliable_color=[0, 255, 0],
        unidentified_color=[255, 165, 0],
        cross_color=[255, 40, 40],
        label_color=[255, 230, 0],
        draw_ellipses=true,
        draw_center_cross=true,
        draw_id_label=true,
        ellipse_samples=128,
    ))]
    fn new(
        reliable_color: [u8; 3],
        unidentified_color: [u8; 3],
        cross_color: [u8; 3],
        label_color: [u8; 3],
        draw_ellipses: bool,
        draw_center_cross: bool,
        draw_id_label: bool,
        ellipse_samples: usize,
    ) -> Self {
        Self {
            inner: OverlayStyle {
                reliable_color,
                unidentified_color,
                cross_color,
                label_color,
                draw_ellipses,
                draw_center_cross,
                draw_id_label,
                ellipse_samples,
            },
        }
    }

    #[getter]
    fn reliable_color(&self) -> (u8, u8, u8) {
        let c = self.inner.reliable_color;
        (c[0], c[1], c[2])
    }
    #[setter]
    fn set_reliable_color(&mut self, c: [u8; 3]) {
        self.inner.reliable_color = c;
    }

    #[getter]
    fn unidentified_color(&self) -> (u8, u8, u8) {
        let c = self.inner.unidentified_color;
        (c[0], c[1], c[2])
    }
    #[setter]
    fn set_unidentified_color(&mut self, c: [u8; 3]) {
        self.inner.unidentified_color = c;
    }

    #[getter]
    fn cross_color(&self) -> (u8, u8, u8) {
        let c = self.inner.cross_color;
        (c[0], c[1], c[2])
    }
    #[setter]
    fn set_cross_color(&mut self, c: [u8; 3]) {
        self.inner.cross_color = c;
    }

    #[getter]
    fn label_color(&self) -> (u8, u8, u8) {
        let c = self.inner.label_color;
        (c[0], c[1], c[2])
    }
    #[setter]
    fn set_label_color(&mut self, c: [u8; 3]) {
        self.inner.label_color = c;
    }

    #[getter]
    fn draw_ellipses(&self) -> bool {
        self.inner.draw_ellipses
    }
    #[setter]
    fn set_draw_ellipses(&mut self, v: bool) {
        self.inner.draw_ellipses = v;
    }

    #[getter]
    fn draw_center_cross(&self) -> bool {
        self.inner.draw_center_cross
    }
    #[setter]
    fn set_draw_center_cross(&mut self, v: bool) {
        self.inner.draw_center_cross = v;
    }

    #[getter]
    fn draw_id_label(&self) -> bool {
        self.inner.draw_id_label
    }
    #[setter]
    fn set_draw_id_label(&mut self, v: bool) {
        self.inner.draw_id_label = v;
    }

    #[getter]
    fn ellipse_samples(&self) -> usize {
        self.inner.ellipse_samples
    }
    #[setter]
    fn set_ellipse_samples(&mut self, v: usize) {
        self.inner.ellipse_samples = v;
    }

    fn __repr__(&self) -> String {
        format!(
            "OverlayStyle(draw_ellipses={}, draw_center_cross={}, draw_id_label={})",
            self.inner.draw_ellipses, self.inner.draw_center_cross, self.inner.draw_id_label
        )
    }
}

fn expand_to_3ch(image: &Bound<'_, PyAny>) -> PyResult<(Vec<u8>, usize, usize)> {
    if let Ok(a2) = image.extract::<PyReadonlyArray2<'_, u8>>() {
        let shape = a2.shape();
        let (h, w) = (shape[0], shape[1]);
        if w == 0 || h == 0 {
            return Err(InvalidImageError::new_err("empty overlay image"));
        }
        let mut out = Vec::with_capacity(h * w * 3);
        if let Ok(slice) = a2.as_slice() {
            for &g in slice {
                out.extend_from_slice(&[g, g, g]);
            }
        } else {
            for &g in a2.as_array().iter() {
                out.extend_from_slice(&[g, g, g]);
            }
        }
        return Ok((out, w, h));
    }

    if let Ok(a3) = image.extract::<PyReadonlyArray3<'_, u8>>() {
        let shape = a3.shape();
        let (h, w, c) = (shape[0], shape[1], shape[2]);
        if w == 0 || h == 0 {
            return Err(InvalidImageError::new_err("empty overlay image"));
        }
        return match c {
            1 => {
                let mut out = Vec::with_capacity(h * w * 3);
                for &g in a3.as_array().iter() {
                    out.extend_from_slice(&[g, g, g]);
                }
                Ok((out, w, h))
            }
            3 => {
                let buf = if let Ok(slice) = a3.as_slice() {
                    slice.to_vec()
                } else {
                    let view = a3.as_array();
                    let mut v = Vec::with_capacity(h * w * 3);
                    for y in 0..h {
                        for x in 0..w {
                            v.push(view[[y, x, 0]]);
                            v.push(view[[y, x, 1]]);
                            v.push(view[[y, x, 2]]);
                        }
                    }
                    v
                };
                Ok((buf, w, h))
            }
            4 => {
                let mut out = Vec::with_capacity(h * w * 3);
                if let Ok(slice) = a3.as_slice() {
                    for px in slice.chunks_exact(4) {
                        out.extend_from_slice(&[px[0], px[1], px[2]]);
                    }
                } else {
                    let view = a3.as_array();
                    for y in 0..h {
                        for x in 0..w {
                            out.push(view[[y, x, 0]]);
                            out.push(view[[y, x, 1]]);
                            out.push(view[[y, x, 2]]);
                        }
                    }
                }
                Ok((out, w, h))
            }
            _ => Err(InvalidImageError::new_err(format!(
                "invalid overlay channel count ({c}, expected 1, 3, or 4)"
            ))),
        };
    }

    Err(InvalidImageError::new_err(
        "expected a uint8 NumPy array with shape (H, W) or (H, W, 1|3|4)",
    ))
}

/// Low-level overlay renderer operating on a `uint8` NumPy array (GIL released).
#[pyfunction]
#[pyo3(signature = (image, markers, *, style=None, color_order="rgb"))]
pub(crate) fn draw_overlay_array<'py>(
    py: Python<'py>,
    image: &Bound<'py, PyAny>,
    markers: Vec<PyMarker>,
    style: Option<PyOverlayStyle>,
    color_order: &str,
) -> PyResult<Bound<'py, PyArray3<u8>>> {
    let order = ColorOrder::parse(color_order)?;
    let (mut buf, w, h) = expand_to_3ch(image)?;
    let width =
        u32::try_from(w).map_err(|_| InvalidImageError::new_err("image width exceeds u32::MAX"))?;
    let height = u32::try_from(h)
        .map_err(|_| InvalidImageError::new_err("image height exceeds u32::MAX"))?;

    let raw_markers: Vec<DetectedMarker> = markers.into_iter().map(|m| m.inner).collect();
    let style = style.map(|s| s.inner).unwrap_or_default();

    py.detach(|| {
        draw_markers_raw(
            &mut buf,
            width,
            height,
            &raw_markers,
            &style,
            order.is_bgr(),
        )
    })
    .map_err(crate::map_core_error)?;

    PyArray1::from_vec(py, buf).reshape([h, w, 3])
}

/// Low-level overlay renderer loading an image file from disk (GIL released).
#[pyfunction]
#[pyo3(signature = (path, markers, *, style=None, color_order="rgb"))]
pub(crate) fn draw_overlay_file<'py>(
    py: Python<'py>,
    path: PathBuf,
    markers: Vec<PyMarker>,
    style: Option<PyOverlayStyle>,
    color_order: &str,
) -> PyResult<Bound<'py, PyArray3<u8>>> {
    let order = ColorOrder::parse(color_order)?;
    let raw_markers: Vec<DetectedMarker> = markers.into_iter().map(|m| m.inner).collect();
    let style = style.map(|s| s.inner).unwrap_or_default();

    let (buf, w, h) = py.detach(move || -> PyResult<(Vec<u8>, usize, usize)> {
        let dyn_img = image::open(&path).map_err(|e| match e {
            image::ImageError::IoError(io_err) => PyErr::from(io_err),
            other => {
                InvalidImageError::new_err(format!("failed to load '{}': {other}", path.display()))
            }
        })?;
        let mut rgb = render_overlay(&dyn_img, &raw_markers, &style);
        let (w, h) = (rgb.width() as usize, rgb.height() as usize);
        if order.is_bgr() {
            for px in rgb.as_mut().chunks_exact_mut(3) {
                px.swap(0, 2);
            }
        }
        Ok((rgb.into_raw(), w, h))
    })?;

    PyArray1::from_vec(py, buf).reshape([h, w, 3])
}

/// Low-level overlay renderer decoding encoded image bytes in memory (GIL released).
#[pyfunction]
#[pyo3(signature = (data, markers, *, style=None, color_order="rgb"))]
pub(crate) fn draw_overlay_bytes<'py>(
    py: Python<'py>,
    data: &Bound<'_, PyBytes>,
    markers: Vec<PyMarker>,
    style: Option<PyOverlayStyle>,
    color_order: &str,
) -> PyResult<Bound<'py, PyArray3<u8>>> {
    let order = ColorOrder::parse(color_order)?;
    let raw_markers: Vec<DetectedMarker> = markers.into_iter().map(|m| m.inner).collect();
    let style = style.map(|s| s.inner).unwrap_or_default();
    let owned = data.as_bytes().to_vec();

    let (buf, w, h) = py.detach(move || -> PyResult<(Vec<u8>, usize, usize)> {
        let dyn_img = image::load_from_memory(&owned).map_err(|e| {
            InvalidImageError::new_err(format!("failed to decode image bytes: {e}"))
        })?;
        let mut rgb = render_overlay(&dyn_img, &raw_markers, &style);
        let (w, h) = (rgb.width() as usize, rgb.height() as usize);
        if order.is_bgr() {
            for px in rgb.as_mut().chunks_exact_mut(3) {
                px.swap(0, 2);
            }
        }
        Ok((rgb.into_raw(), w, h))
    })?;

    PyArray1::from_vec(py, buf).reshape([h, w, 3])
}

/// Render an 8x8 supersampled grayscale CCTag target as a `uint8` NumPy array (GIL released).
///
/// Raises `InvalidParamsError` if `size < 16` or `margin_ratio` is outside `[0.0, 0.45)`,
/// and `BankError` if `crowns` is not 3 or 4 or `marker_id` is out of range.
#[pyfunction]
#[pyo3(signature = (marker_id, *, crowns=3, size=600, margin_ratio=0.15, add_cross=false))]
pub(crate) fn generate<'py>(
    py: Python<'py>,
    marker_id: usize,
    crowns: usize,
    size: u32,
    margin_ratio: f32,
    add_cross: bool,
) -> PyResult<Bound<'py, PyArray2<u8>>> {
    let gray = py
        .detach(|| render_marker_gray_with_cross(marker_id, crowns, size, margin_ratio, add_cross))
        .map_err(crate::map_core_error)?;
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    PyArray1::from_vec(py, gray.into_raw()).reshape([h, w])
}

/// Generate a standalone vector SVG CCTag target sized in millimeters.
///
/// Raises `InvalidParamsError` for invalid dimensions and `BankError` for invalid `crowns`/`marker_id`.
#[pyfunction]
#[pyo3(signature = (marker_id, *, crowns=3, outer_radius_mm=50.0, margin_mm=15.0, show_id_label=true, add_cross=false))]
pub(crate) fn generate_svg(
    marker_id: usize,
    crowns: usize,
    outer_radius_mm: f32,
    margin_mm: f32,
    show_id_label: bool,
    add_cross: bool,
) -> PyResult<String> {
    render_marker_svg_with_cross(
        marker_id,
        crowns,
        outer_radius_mm,
        margin_mm,
        show_id_label,
        add_cross,
    )
    .map_err(crate::map_core_error)
}

fn parse_paper_size(paper: &str) -> PyResult<PaperSize> {
    if paper.eq_ignore_ascii_case("a4") {
        Ok(PaperSize::A4)
    } else if paper.eq_ignore_ascii_case("letter") {
        Ok(PaperSize::Letter)
    } else if paper.eq_ignore_ascii_case("a3") {
        Ok(PaperSize::A3)
    } else {
        Err(InvalidParamsError::new_err(format!(
            "unsupported paper size '{paper}' (expected 'a4', 'letter', or 'a3')"
        )))
    }
}

/// Generate a multi-page printable PDF 1.4 marker sheet as raw bytes.
///
/// Returns pure vector PDF bytes that can be written directly to a ``.pdf`` file or served
/// over HTTP. Print at **100% / Actual Size** and verify the 50 mm scale bar on every page.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (
    ids,
    crowns=3,
    paper="a4",
    outer_radius_mm=35.0,
    cell_margin_mm=12.0,
    page_margin_mm=12.0,
    show_id_label=true,
    add_cross=false,
    crop_marks=true,
    show_ruler=true,
))]
pub(crate) fn generate_pdf_sheet<'py>(
    py: Python<'py>,
    ids: Vec<usize>,
    crowns: usize,
    paper: &str,
    outer_radius_mm: f32,
    cell_margin_mm: f32,
    page_margin_mm: f32,
    show_id_label: bool,
    add_cross: bool,
    crop_marks: bool,
    show_ruler: bool,
) -> PyResult<Bound<'py, PyBytes>> {
    let options = PdfSheetOptions {
        paper: parse_paper_size(paper)?,
        outer_radius_mm,
        cell_margin_mm,
        page_margin_mm,
        show_id_label,
        add_cross,
        crop_marks,
        show_ruler,
    };
    let pdf = py
        .detach(|| render_marker_sheet_pdf(&ids, crowns, &options))
        .map_err(crate::map_core_error)?;
    Ok(PyBytes::new(py, &pdf))
}
