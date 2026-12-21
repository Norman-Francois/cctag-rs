//! Zero-copy conversion (on C-contiguous arrays) from NumPy buffers to `GrayImage` / RGB / BGR.

use image::GrayImage;
use numpy::{PyReadonlyArray2, PyReadonlyArray3, PyUntypedArrayMethods};
use pyo3::prelude::*;

use crate::InvalidImageError;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum ColorOrder {
    Rgb,
    Bgr,
}

impl ColorOrder {
    pub(crate) fn parse(s: &str) -> PyResult<Self> {
        if s.eq_ignore_ascii_case("rgb") {
            Ok(Self::Rgb)
        } else if s.eq_ignore_ascii_case("bgr") {
            Ok(Self::Bgr)
        } else {
            Err(InvalidImageError::new_err(format!(
                "invalid color_order '{s}' (expected 'rgb' or 'bgr')"
            )))
        }
    }

    #[inline]
    pub(crate) fn is_bgr(self) -> bool {
        matches!(self, Self::Bgr)
    }
}

pub(crate) fn gray_from_array2(arr: PyReadonlyArray2<'_, u8>) -> PyResult<GrayImage> {
    let shape = arr.shape();
    let (h, w) = (shape[0], shape[1]);
    if w == 0 || h == 0 {
        return Err(InvalidImageError::new_err("empty image (zero dimension)"));
    }
    let width =
        u32::try_from(w).map_err(|_| InvalidImageError::new_err("image width exceeds u32::MAX"))?;
    let height = u32::try_from(h)
        .map_err(|_| InvalidImageError::new_err("image height exceeds u32::MAX"))?;

    if let Ok(slice) = arr.as_slice() {
        return cctag_core::color_buffer_to_gray(slice, width, height, 1, false)
            .map_err(crate::map_core_error);
    }

    // Fallback for non-contiguous NumPy slices/views (e.g., slicing or flipping).
    let view = arr.as_array();
    let buf: Vec<u8> = view.iter().copied().collect();
    GrayImage::from_raw(width, height, buf)
        .ok_or_else(|| InvalidImageError::new_err("invalid non-contiguous grayscale buffer"))
}

pub(crate) fn gray_from_array3(
    arr: PyReadonlyArray3<'_, u8>,
    order: ColorOrder,
) -> PyResult<GrayImage> {
    let shape = arr.shape();
    let (h, w, c) = (shape[0], shape[1], shape[2]);
    if w == 0 || h == 0 {
        return Err(InvalidImageError::new_err("empty image (zero dimension)"));
    }
    if !matches!(c, 1 | 3 | 4) {
        return Err(InvalidImageError::new_err(format!(
            "invalid channel count ({c}, expected 1, 3, or 4)"
        )));
    }
    let width =
        u32::try_from(w).map_err(|_| InvalidImageError::new_err("image width exceeds u32::MAX"))?;
    let height = u32::try_from(h)
        .map_err(|_| InvalidImageError::new_err("image height exceeds u32::MAX"))?;

    if let Ok(slice) = arr.as_slice() {
        return cctag_core::color_buffer_to_gray(slice, width, height, c, order.is_bgr())
            .map_err(crate::map_core_error);
    }

    // Fallback for non-contiguous views (e.g., frame[::-1, :, :] or OpenCV ROIs):
    // compute BT.601 luminance directly into a single H*W buffer without an intermediate copy.
    let view = arr.as_array();
    let mut gray_buf = Vec::with_capacity(h * w);
    match c {
        1 => {
            for y in 0..h {
                for x in 0..w {
                    gray_buf.push(view[[y, x, 0]]);
                }
            }
        }
        3 | 4 => {
            let is_bgr = order.is_bgr();
            for y in 0..h {
                for x in 0..w {
                    let (r, g, b) = if is_bgr {
                        (view[[y, x, 2]], view[[y, x, 1]], view[[y, x, 0]])
                    } else {
                        (view[[y, x, 0]], view[[y, x, 1]], view[[y, x, 2]])
                    };
                    let luma = ((19_595 * r as u32 + 38_470 * g as u32 + 7_471 * b as u32 + 32_768)
                        >> 16) as u8;
                    gray_buf.push(luma);
                }
            }
        }
        _ => unreachable!(),
    }
    GrayImage::from_raw(width, height, gray_buf)
        .ok_or_else(|| InvalidImageError::new_err("invalid non-contiguous color buffer"))
}

/// Converts a NumPy view (2D grayscale or 3D 1/3/4 channels) into a `GrayImage`.
pub(crate) fn gray_from_pyany(obj: &Bound<'_, PyAny>, order: ColorOrder) -> PyResult<GrayImage> {
    if let Ok(a2) = obj.extract::<PyReadonlyArray2<'_, u8>>() {
        return gray_from_array2(a2);
    }
    if let Ok(a3) = obj.extract::<PyReadonlyArray3<'_, u8>>() {
        return gray_from_array3(a3, order);
    }
    Err(InvalidImageError::new_err(
        "expected a uint8 NumPy array with shape (H, W) or (H, W, 1|3|4)",
    ))
}
