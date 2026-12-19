//! Python bindings (`_cctag`) for `cctag-core` via PyO3 and `rust-numpy`.

mod detector;
mod extras;
mod image_io;
mod marker;
mod params;

use pyo3::exceptions::{PyException, PyIOError};
use pyo3::prelude::*;

pyo3::create_exception!(
    _cctag,
    CctagError,
    PyException,
    "Base exception raised by cctag."
);
pyo3::create_exception!(
    _cctag,
    InvalidParamsError,
    CctagError,
    "Invalid detection parameters."
);
pyo3::create_exception!(
    _cctag,
    InvalidImageError,
    CctagError,
    "Empty, corrupted, or unsupported image format/dtype."
);
pyo3::create_exception!(
    _cctag,
    BankError,
    CctagError,
    "Error loading or identifying a signature in the marker bank."
);

pub(crate) fn map_core_error(err: cctag_core::CctagError) -> PyErr {
    let msg = err.to_string();
    match err {
        cctag_core::CctagError::Config(_) => InvalidParamsError::new_err(msg),
        cctag_core::CctagError::InvalidImage(_) => InvalidImageError::new_err(msg),
        cctag_core::CctagError::Bank(_) => BankError::new_err(msg),
        cctag_core::CctagError::Io(_) => PyIOError::new_err(msg),
        cctag_core::CctagError::EllipseFitting(_) | cctag_core::CctagError::Identification(_) => {
            CctagError::new_err(msg)
        }
        // Fallback for future non-exhaustive CctagError variants.
        _ => CctagError::new_err(msg),
    }
}

#[pymodule]
fn _cctag(py: Python<'_>, m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;

    m.add("CctagError", py.get_type::<CctagError>())?;
    m.add("InvalidParamsError", py.get_type::<InvalidParamsError>())?;
    m.add("InvalidImageError", py.get_type::<InvalidImageError>())?;
    m.add("BankError", py.get_type::<BankError>())?;

    m.add_class::<params::PyParams>()?;
    m.add_class::<params::PyMarkerBank>()?;
    m.add_class::<marker::PyStatus>()?;
    m.add_class::<marker::PyEllipse>()?;
    m.add_class::<marker::PyMarker>()?;
    m.add_class::<detector::PyDetector>()?;
    m.add_class::<extras::PyOverlayStyle>()?;

    m.add_function(wrap_pyfunction!(extras::draw_overlay_array, m)?)?;
    m.add_function(wrap_pyfunction!(extras::draw_overlay_file, m)?)?;
    m.add_function(wrap_pyfunction!(extras::draw_overlay_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(extras::generate, m)?)?;
    m.add_function(wrap_pyfunction!(extras::generate_pdf_sheet, m)?)?;
    m.add_function(wrap_pyfunction!(extras::generate_svg, m)?)?;
    Ok(())
}
