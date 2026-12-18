//! Conversion zéro-copie (sur tableaux C-contigus) des tampons NumPy vers `GrayImage` / RGB / BGR.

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
                "color_order invalide '{s}' (attendu 'rgb' ou 'bgr')"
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
        return Err(InvalidImageError::new_err("image vide (dimension nulle)"));
    }
    let width =
        u32::try_from(w).map_err(|_| InvalidImageError::new_err("largeur trop grande pour u32"))?;
    let height =
        u32::try_from(h).map_err(|_| InvalidImageError::new_err("hauteur trop grande pour u32"))?;

    if let Ok(slice) = arr.as_slice() {
        return cctag_core::color_buffer_to_gray(slice, width, height, 1, false)
            .map_err(crate::map_core_error);
    }

    // Repli pour tranches/vues NumPy non contiguës (ex. slicing/flip).
    let view = arr.as_array();
    let buf: Vec<u8> = view.iter().copied().collect();
    GrayImage::from_raw(width, height, buf)
        .ok_or_else(|| InvalidImageError::new_err("tampon gris non contigu invalide"))
}

pub(crate) fn gray_from_array3(
    arr: PyReadonlyArray3<'_, u8>,
    order: ColorOrder,
) -> PyResult<GrayImage> {
    let shape = arr.shape();
    let (h, w, c) = (shape[0], shape[1], shape[2]);
    if w == 0 || h == 0 {
        return Err(InvalidImageError::new_err("image vide (dimension nulle)"));
    }
    if !matches!(c, 1 | 3 | 4) {
        return Err(InvalidImageError::new_err(format!(
            "nombre de canaux invalide ({c}, attendu 1, 3 ou 4)"
        )));
    }
    let width =
        u32::try_from(w).map_err(|_| InvalidImageError::new_err("largeur trop grande pour u32"))?;
    let height =
        u32::try_from(h).map_err(|_| InvalidImageError::new_err("hauteur trop grande pour u32"))?;

    if let Ok(slice) = arr.as_slice() {
        return cctag_core::color_buffer_to_gray(slice, width, height, c, order.is_bgr())
            .map_err(crate::map_core_error);
    }

    // Repli pour vues non contiguës (ex. frame[::-1, :, :] ou ROI OpenCV).
    let view = arr.as_array();
    let mut contiguous = Vec::with_capacity(h * w * c);
    for y in 0..h {
        for x in 0..w {
            for ch in 0..c {
                contiguous.push(view[[y, x, ch]]);
            }
        }
    }
    cctag_core::color_buffer_to_gray(&contiguous, width, height, c, order.is_bgr())
        .map_err(crate::map_core_error)
}

/// Convertit une vue NumPy (2D gris ou 3D 1/3/4 canaux) en `GrayImage`.
pub(crate) fn gray_from_pyany(obj: &Bound<'_, PyAny>, order: ColorOrder) -> PyResult<GrayImage> {
    if let Ok(a2) = obj.extract::<PyReadonlyArray2<'_, u8>>() {
        return gray_from_array2(a2);
    }
    if let Ok(a3) = obj.extract::<PyReadonlyArray3<'_, u8>>() {
        return gray_from_array3(a3, order);
    }
    Err(InvalidImageError::new_err(
        "tableau NumPy uint8 attendu de forme (H, W) ou (H, W, 1|3|4)",
    ))
}
