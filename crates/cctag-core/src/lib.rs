//! # CCTag Rust (`cctag-core`)
//!
//! Deterministic, parallelized **unofficial, independent pure-Rust** port of [`alicevision/CCTag`](https://github.com/alicevision/CCTag)
//! (not affiliated with, maintained by, or endorsed by the AliceVision organization)
//! — a concentric circular fiducial marker detector and identifier (Calvet et al., CVPR 2016)
//! built for photogrammetry, robotics, and metrology.
//!
//! - **Zero C++ dependencies**: no OpenCV, Eigen, Boost, or CUDA required.
//! - **Bit-exact determinism**: identical outputs regardless of thread count
//!   ([`Params::num_threads`]), using ordered reductions under `rayon`.
//! - **Bounded RAM on 24+ MP images**: compact `4 B/px` lookup grid, layer-by-layer processing
//!   without redundant clones, and batch concurrency capped by [`Params::max_concurrent_images`].
//! - **Flat FFI-ready API**: no generics, traits, or lifetimes in root public signatures.
//!
//! ## Guides and handbook (`cargo doc`)
//!
//! Explore the integrated handbook in [`guides`]:
//! - [`guides::user_guide`]: 3/4-crown markers, capture best practices, CLI reference, recipes, RAM/CPU sizing;
//! - [`guides::rust_api`]: Rust integration, [`Detector`], batch mode, custom banks, ellipses, homography, FFI;
//! - [`guides::parameters`]: all 33 [`Params`] fields, validation rules, and built-in presets;
//! - [`guides::algorithm`]: mathematical pipeline S1–S7, coordinate conventions, and Rayon determinism;
//! - [`guides::architecture`]: layered design, C++ oracle validation, benchmarks, and ADRs 0001–0039.
//!
//! ## Quick start
//!
//! ```rust
//! use cctag_core::{detect, DetectionStatus, Params};
//! use image::{GrayImage, Luma};
//!
//! // Minimal test image (real images contain 3- or 4-crown CCTag markers).
//! let img = GrayImage::from_pixel(64, 64, Luma([255]));
//! let params = Params {
//!     n_crowns: 3,
//!     num_threads: Some(1), // or None to use all CPU cores
//!     ..Params::default()
//! };
//!
//! let markers = detect(&img, &params)?;
//! let reliable_count = markers
//!     .iter()
//!     .filter(|m| m.status == DetectionStatus::Reliable)
//!     .count();
//! assert_eq!(reliable_count, 0);
//! # Ok::<(), cctag_core::CctagError>(())
//! ```
//!
//! ## Cargo features
//!
//! - **`parallel`** *(enabled by default)*: intra-image and batch CPU parallelism via `rayon`.
//!   Disable with `default-features = false` to build without `rayon`.
//! - **`serde`** *(enabled by default)*: `Serialize` / `Deserialize` derives on public types.
//! - **`image-io`** *(enabled by default)*: PNG/JPEG/TIFF/BMP codecs and `detect_file`.
//! - **`pdf`** *(enabled by default)*: pure-Rust printable marker sheet PDF generator via `pdf-writer`.
//! - **`overlay`**: pure-Rust rendering helpers for annotated RGB/BGR images and raw buffers.
//! - **`internals`**: exposes internal modules `imaging`, `detection`, and `identify`.

#![forbid(unsafe_code)]

pub mod bank;
pub mod error;
pub mod generator;
pub mod geom;
#[cfg(doc)]
pub mod guides;
#[cfg(feature = "overlay")]
pub mod overlay;
mod parallel;
pub mod params;
#[cfg(feature = "pdf")]
pub mod pdf;

/// Image layer (named `imaging` to avoid colliding with the `image` crate).
#[cfg(feature = "internals")]
#[path = "image/mod.rs"]
pub mod imaging;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "image/mod.rs"]
pub(crate) mod imaging;

#[cfg(feature = "internals")]
#[path = "detect/mod.rs"]
pub mod detection;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "detect/mod.rs"]
pub(crate) mod detection;

#[cfg(feature = "internals")]
#[path = "identify/mod.rs"]
pub mod identify;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "identify/mod.rs"]
pub(crate) mod identify;

pub use bank::{MarkerBank, MAX_IDENTIFICATION_DISTANCE};
pub use error::{CctagError, Result};
pub use generator::{
    render_marker_gray, render_marker_gray_with_cross, render_marker_svg,
    render_marker_svg_with_cross,
};
pub use geom::{EdgeId, EdgePoint, Ellipse, Point2};
pub use params::Params;
#[cfg(feature = "pdf")]
pub use pdf::{render_marker_sheet_pdf, PaperSize, PdfSheetOptions};

#[cfg(feature = "serde")]
use serde::Serialize;

/// Scalar type used across the entire pipeline (ADR-0003).
pub type Scalar = f32;

/// Status of a detected marker candidate (ADR-0009).
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum DetectionStatus {
    /// Reliably identified: the only status considered valid by CCTag.
    Reliable,
    /// Geometrically localized, but identification did not succeed.
    Unidentified,
    /// No radial cuts could be selected during identification.
    NoSelectedCuts,
    /// Rejected by geometric validation checks.
    Rejected,
}

/// Detected marker: flat public API without lifetimes or generics (ADR-0001).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct DetectedMarker {
    /// 0-based marker bank ID (`0..=31` for 3 crowns, `0..=127` for 4 crowns),
    /// matching `CCTag::id()` in the C++ implementation.
    pub id: Option<usize>,
    /// Estimated subpixel image center.
    pub center: Point2,
    /// Concentric ellipses, ordered from innermost to outermost.
    pub ellipses: Vec<Ellipse>,
    /// Image-to-marker-plane homography in row-major order.
    pub homography: [f32; 9],
    /// Index of the pyramid layer where the marker was originally detected.
    pub pyramid_level: usize,
    /// Scale factor between that pyramid layer and the original image.
    pub scale: f32,
    /// Marker quality score: `1.0 / residual` (with `residual >= 1e-6`) when
    /// identification runs (`do_identification == true`), or `scale * sum(normGradient)`
    /// in localization-only mode (`do_identification == false`).
    pub quality: f32,
    /// Final classification status of this candidate.
    pub status: DetectionStatus,
}

impl DetectedMarker {
    /// Returns `true` if the marker was reliably identified ([`DetectionStatus::Reliable`]).
    #[inline]
    pub fn is_reliable(&self) -> bool {
        self.status == DetectionStatus::Reliable
    }

    /// Outermost ellipse (reference boundary circle in the marker plane).
    #[inline]
    pub fn outer_ellipse(&self) -> Option<&Ellipse> {
        self.ellipses.last()
    }

    /// Innermost detected or reprojected ellipse.
    #[inline]
    pub fn inner_ellipse(&self) -> Option<&Ellipse> {
        self.ellipses.first()
    }

    /// Projects an image point `(x, y)` (pixels) into the normalized marker plane
    /// (where the outer ellipse maps to the unit circle centered at `(0, 0)`).
    pub fn image_to_plane(&self, p: Point2) -> Option<Point2> {
        let h = &self.homography;
        let x = h[0] * p.x + h[1] * p.y + h[2];
        let y = h[3] * p.x + h[4] * p.y + h[5];
        let w = h[6] * p.x + h[7] * p.y + h[8];
        if !w.is_finite() || w.abs() <= f32::EPSILON {
            None
        } else {
            Some(Point2::new(x / w, y / w))
        }
    }

    /// Projects a point from the normalized marker plane back to image pixel coordinates.
    pub fn plane_to_image(&self, p: Point2) -> Option<Point2> {
        let h = nalgebra::Matrix3::from_row_slice(&self.homography);
        let inv = h.try_inverse()?;
        let x = inv[(0, 0)] * p.x + inv[(0, 1)] * p.y + inv[(0, 2)];
        let y = inv[(1, 0)] * p.x + inv[(1, 1)] * p.y + inv[(1, 2)];
        let w = inv[(2, 0)] * p.x + inv[(2, 1)] * p.y + inv[(2, 2)];
        if !w.is_finite() || w.abs() <= f32::EPSILON {
            None
        } else {
            Some(Point2::new(x / w, y / w))
        }
    }

    /// Projects the 4 corners of the circumscribed square `[-1, 1]²` into image coordinates.
    pub fn quad_corners(&self) -> Option<[Point2; 4]> {
        Some([
            self.plane_to_image(Point2::new(-1.0, -1.0))?,
            self.plane_to_image(Point2::new(1.0, -1.0))?,
            self.plane_to_image(Point2::new(1.0, 1.0))?,
            self.plane_to_image(Point2::new(-1.0, 1.0))?,
        ])
    }

    /// Axis-aligned bounding box of the outer ellipse: `(min, max)`.
    pub fn bounding_box(&self) -> Option<(Point2, Point2)> {
        self.outer_ellipse().map(Ellipse::bounding_box)
    }
}

/// Main entry point: detects markers in a grayscale image using the built-in bank
/// for `params.n_crowns`.
pub fn detect(image: &image::GrayImage, params: &Params) -> Result<Vec<DetectedMarker>> {
    let bank = MarkerBank::new(params.n_crowns)?;
    detect_with_bank(image, params, &bank)
}

/// Detects markers in a grayscale image using an explicit (file-loaded or custom) bank.
pub fn detect_with_bank(
    image: &image::GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    if bank.is_empty() {
        return Err(CctagError::Bank("marker bank is empty".into()));
    }
    detection::detect_pipeline(image, params, bank)
}

/// Loads an image from disk (PNG, JPEG, TIFF, BMP) and detects markers in it.
#[cfg(feature = "image-io")]
pub fn detect_file(
    path: impl AsRef<std::path::Path>,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let img = image::open(path.as_ref())
        .map_err(|e| CctagError::InvalidImage(e.to_string()))?
        .to_luma8();
    detect(&img, params)
}

/// Detects markers in an [`image::DynamicImage`] (converted to 8-bit luminance).
pub fn detect_image(image: &image::DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>> {
    detect(&image.to_luma8(), params)
}

/// Maximum supported image width or height in pixels (`32_768`).
///
/// Guarantees that image dimensions and padded Canny buffer indices
/// (`(width + 2) * (height + 2)`) never overflow signed 32-bit indices.
pub const MAX_IMAGE_DIMENSION: u32 = 32_768;

pub(crate) fn validate_image_dimensions(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(CctagError::InvalidImage(
            "image dimensions must be non-zero".into(),
        ));
    }
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(CctagError::InvalidImage(format!(
            "image dimensions ({width}x{height}) exceed maximum supported size ({MAX_IMAGE_DIMENSION}x{MAX_IMAGE_DIMENSION})"
        )));
    }
    Ok(())
}

fn raw_gray_to_image(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
) -> Result<image::GrayImage> {
    validate_image_dimensions(width, height)?;
    let w = width as usize;
    let h = height as usize;
    if stride < w {
        return Err(CctagError::InvalidImage(format!(
            "stride ({stride}) is smaller than image width ({w})"
        )));
    }
    let required = (h - 1)
        .checked_mul(stride)
        .and_then(|off| off.checked_add(w))
        .ok_or_else(|| CctagError::InvalidImage("image buffer size overflow".into()))?;
    if data.len() < required {
        return Err(CctagError::InvalidImage(format!(
            "image buffer too small ({} bytes < {required} required)",
            data.len()
        )));
    }
    if stride == w {
        image::GrayImage::from_raw(width, height, data[..w * h].to_vec())
    } else {
        let mut buf = Vec::with_capacity(w * h);
        for row in 0..h {
            let start = row * stride;
            buf.extend_from_slice(&data[start..start + w]);
        }
        image::GrayImage::from_raw(width, height, buf)
    }
    .ok_or_else(|| CctagError::InvalidImage("invalid grayscale buffer".into()))
}

/// Detects markers from a raw 8-bit grayscale buffer (`u8`) with explicit row `stride`
/// (bytes per row, useful for cameras, GStreamer, and FFI).
pub fn detect_raw_gray(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let gray = raw_gray_to_image(data, width, height, stride)?;
    detect(&gray, params)
}

#[inline]
fn rgb_to_luma(r: u8, g: u8, b: u8) -> u8 {
    // Fixed-point BT.601 coefficients (matching OpenCV cvtColor BGR2GRAY / RGB2GRAY).
    // Exact sum: 19595 + 38470 + 7471 = 65536, preserving r == g == b -> v bit-for-bit.
    ((19_595 * r as u32 + 38_470 * g as u32 + 7_471 * b as u32 + 32_768) >> 16) as u8
}

/// Converts a raw interleaved buffer (1, 3, or 4 channels, RGB or BGR) into an 8-bit
/// luminance image without allocating an intermediate color copy (OpenCV-compatible BT.601).
pub fn color_buffer_to_gray(
    data: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    bgr: bool,
) -> Result<image::GrayImage> {
    if !matches!(channels, 1 | 3 | 4) {
        return Err(CctagError::InvalidImage(format!(
            "unsupported channel count ({channels}, expected 1, 3, or 4)"
        )));
    }
    validate_image_dimensions(width, height)?;
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(channels))
        .ok_or_else(|| CctagError::InvalidImage("image buffer size overflow".into()))?;
    if data.len() != expected {
        return Err(CctagError::InvalidImage(format!(
            "invalid image buffer ({} bytes for {width}x{height}x{channels})",
            data.len()
        )));
    }
    let gray_buf: Vec<u8> = match channels {
        1 => data.to_vec(),
        3 => data
            .chunks_exact(3)
            .map(|c| {
                if bgr {
                    rgb_to_luma(c[2], c[1], c[0])
                } else {
                    rgb_to_luma(c[0], c[1], c[2])
                }
            })
            .collect(),
        4 => data
            .chunks_exact(4)
            .map(|c| {
                if bgr {
                    rgb_to_luma(c[2], c[1], c[0])
                } else {
                    rgb_to_luma(c[0], c[1], c[2])
                }
            })
            .collect(),
        _ => unreachable!(),
    };
    image::GrayImage::from_raw(width, height, gray_buf)
        .ok_or_else(|| CctagError::InvalidImage("invalid luminance buffer".into()))
}

fn detect_raw_color(
    data: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    bgr: bool,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let gray = color_buffer_to_gray(data, width, height, channels, bgr)?;
    detect(&gray, params)
}

/// Detects markers from a raw RGB24 buffer (`width * height * 3` bytes).
pub fn detect_raw_rgb(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 3, false, params)
}

/// Detects markers from a raw BGR24 buffer (OpenCV order, `width * height * 3` bytes).
pub fn detect_raw_bgr(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 3, true, params)
}

/// Detects markers from a raw RGBA32 buffer (`width * height * 4` bytes, alpha ignored).
pub fn detect_raw_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 4, false, params)
}

/// Detects markers from a raw BGRA32 buffer (OpenCV order with alpha, `width * height * 4` bytes).
pub fn detect_raw_bgra(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 4, true, params)
}

/// Detects markers across a batch of images in parallel (input order preserved).
///
/// Uses the built-in bank for `params.n_crowns`. Parallelism is controlled by
/// `params.num_threads` and the `parallel` Cargo feature.
pub fn detect_batch(
    images: &[&image::GrayImage],
    params: &Params,
) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
    let bank = MarkerBank::new(params.n_crowns)?;
    detect_batch_with_bank(images, params, &bank)
}

/// Batch detection variant with an explicit marker bank (input order preserved).
pub fn detect_batch_with_bank(
    images: &[&image::GrayImage],
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
    params.validate()?;
    if bank.is_empty() {
        return Err(CctagError::Bank("marker bank is empty".into()));
    }
    parallel::run_with_threads(params.num_threads, || {
        #[cfg(feature = "parallel")]
        if params.use_parallel() {
            use rayon::prelude::*;
            let mut out = Vec::with_capacity(images.len());
            for chunk in images.chunks(params.max_concurrent_images) {
                let mut chunk_res: Vec<Result<Vec<DetectedMarker>>> = chunk
                    .par_iter()
                    .map(|image| detection::detect_pipeline_in_pool(image, params, bank))
                    .collect();
                out.append(&mut chunk_res);
            }
            return Ok(out);
        }
        Ok(images
            .iter()
            .map(|image| detection::detect_pipeline_in_pool(image, params, bank))
            .collect())
    })
}

/// Reusable detector holding validated [`Params`] and a preloaded [`MarkerBank`].
#[derive(Clone, Debug)]
pub struct Detector {
    params: Params,
    bank: MarkerBank,
}

impl Detector {
    /// Creates a validated detector using the built-in bank for `params.n_crowns`.
    pub fn new(params: Params) -> Result<Self> {
        params.validate()?;
        let bank = MarkerBank::new(params.n_crowns)?;
        Ok(Self { params, bank })
    }

    /// Creates a validated detector with an explicit (file-loaded or custom) bank.
    pub fn with_bank(params: Params, bank: MarkerBank) -> Result<Self> {
        params.validate()?;
        if bank.is_empty() {
            return Err(CctagError::Bank("marker bank is empty".into()));
        }
        Ok(Self { params, bank })
    }

    /// Returns the validated parameters used by this detector.
    #[inline]
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Returns the marker bank used by this detector.
    #[inline]
    pub fn bank(&self) -> &MarkerBank {
        &self.bank
    }

    /// Detects markers in a grayscale image.
    pub fn detect(&self, image: &image::GrayImage) -> Result<Vec<DetectedMarker>> {
        detect_with_bank(image, &self.params, &self.bank)
    }

    /// Loads an image from disk (PNG, JPEG, TIFF, BMP) and detects markers in it.
    #[cfg(feature = "image-io")]
    pub fn detect_file(&self, path: impl AsRef<std::path::Path>) -> Result<Vec<DetectedMarker>> {
        let img = image::open(path.as_ref())
            .map_err(|e| CctagError::InvalidImage(e.to_string()))?
            .to_luma8();
        self.detect(&img)
    }

    /// Detects markers in an [`image::DynamicImage`] (converted to 8-bit luminance).
    pub fn detect_image(&self, image: &image::DynamicImage) -> Result<Vec<DetectedMarker>> {
        self.detect(&image.to_luma8())
    }

    /// Detects markers from a raw 8-bit grayscale buffer (`u8`) with explicit row `stride`.
    pub fn detect_raw_gray(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
        stride: usize,
    ) -> Result<Vec<DetectedMarker>> {
        let gray = raw_gray_to_image(data, width, height, stride)?;
        self.detect(&gray)
    }

    fn detect_raw_color(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
        channels: usize,
        bgr: bool,
    ) -> Result<Vec<DetectedMarker>> {
        let gray = color_buffer_to_gray(data, width, height, channels, bgr)?;
        self.detect(&gray)
    }

    /// Detects markers from a raw RGB24 buffer (`width * height * 3` bytes).
    pub fn detect_raw_rgb(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 3, false)
    }

    /// Detects markers from a raw BGR24 buffer (OpenCV order, `width * height * 3` bytes).
    pub fn detect_raw_bgr(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 3, true)
    }

    /// Detects markers from a raw RGBA32 buffer (`width * height * 4` bytes, alpha ignored).
    pub fn detect_raw_rgba(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 4, false)
    }

    /// Detects markers from a raw BGRA32 buffer (OpenCV order with alpha, `width * height * 4` bytes).
    pub fn detect_raw_bgra(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 4, true)
    }

    /// Detects markers across a batch of images in parallel (input order preserved).
    pub fn detect_batch(
        &self,
        images: &[&image::GrayImage],
    ) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
        detect_batch_with_bank(images, &self.params, &self.bank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_api_is_deterministic() {
        let img = image::GrayImage::new(8, 8);
        let params = Params::default();
        assert_eq!(
            detect(&img, &params).unwrap(),
            detect(&img, &params).unwrap()
        );
    }

    #[test]
    fn invalid_params_are_rejected() {
        let img = image::GrayImage::new(8, 8);
        let params = Params {
            n_crowns: 5,
            ..Params::default()
        };
        assert!(detect(&img, &params).is_err());

        let zero_threads = Params {
            num_threads: Some(0),
            ..Params::default()
        };
        assert!(zero_threads.validate().is_err());
        assert!(detect(&img, &zero_threads).is_err());

        let zero_concurrent = Params {
            max_concurrent_images: 0,
            ..Params::default()
        };
        assert!(zero_concurrent.validate().is_err());
        assert!(detect(&img, &zero_concurrent).is_err());
    }

    #[test]
    fn raw_gray_and_rgb_and_marker_helpers_work() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);

        // Explicit row stride padding
        let w = gray.width() as usize;
        let h = gray.height() as usize;
        let stride = w + 17;
        let mut padded = vec![123u8; h * stride];
        for y in 0..h {
            padded[y * stride..y * stride + w].copy_from_slice(&gray.as_raw()[y * w..(y + 1) * w]);
        }
        let m_stride = detect_raw_gray(&padded, w as u32, h as u32, stride, &params).unwrap();
        let m_ref = detect(&gray, &params).unwrap();
        assert_eq!(m_stride, m_ref);

        // RGB24 buffer (R=G=B=gray)
        let mut rgb_buf = Vec::with_capacity(w * h * 3);
        for &px in gray.as_raw() {
            rgb_buf.extend_from_slice(&[px, px, px]);
        }
        let m_rgb = detect_raw_rgb(&rgb_buf, w as u32, h as u32, &params).unwrap();
        assert_eq!(m_rgb, m_ref);

        // DetectedMarker helpers
        let marker = m_ref.iter().find(|m| m.is_reliable()).unwrap();
        assert_eq!(marker.id, Some(5));
        assert!(marker.outer_ellipse().is_some());
        assert!(marker.inner_ellipse().is_some());
        let p_plane = marker.image_to_plane(marker.center).unwrap();
        assert!(p_plane.norm() < 0.05);
        let p_back = marker.plane_to_image(p_plane).unwrap();
        assert!((p_back - marker.center).norm() < 1e-3);
        assert!(marker.quad_corners().is_some());
        let (bmin, bmax) = marker.bounding_box().unwrap();
        assert!(bmin.x < marker.center.x && bmax.x > marker.center.x);
        assert!(detect_raw_gray(&[0u8; 4], 4, 4, 4, &params).is_err());
        assert!(detect_raw_rgb(&[0u8; 4], 4, 4, &params).is_err());
        assert!(detect_raw_bgr(&[0u8; 4], 4, 4, &params).is_err());
        assert!(color_buffer_to_gray(&[0u8; 8], 2, 2, 2, false).is_err());
    }

    #[test]
    fn rgb_bgr_rgba_bgra_parity_is_exact() {
        let gray = render_marker_gray(3, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);
        let w = gray.width();
        let h = gray.height();

        // Asymmetric tinted color image (R != G != B) to verify exact channel ordering
        let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
        let mut bgr = Vec::with_capacity(w as usize * h as usize * 3);
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
        for &g in gray.as_raw() {
            let r = g;
            let gr = (g as f32 * 0.90) as u8;
            let b = (g as f32 * 0.55) as u8;
            rgb.extend_from_slice(&[r, gr, b]);
            bgr.extend_from_slice(&[b, gr, r]);
            rgba.extend_from_slice(&[r, gr, b, 200]);
            bgra.extend_from_slice(&[b, gr, r, 42]);
        }

        // Verify BT.601 formula and strict RGB / BGR / RGBA / BGRA parity
        let expected_bt601: Vec<u8> = rgb
            .chunks_exact(3)
            .map(|c| {
                (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64).round() as u8
            })
            .collect();
        let fast_rgb_gray = color_buffer_to_gray(&rgb, w, h, 3, false).unwrap();
        let fast_bgr_gray = color_buffer_to_gray(&bgr, w, h, 3, true).unwrap();
        let fast_rgba_gray = color_buffer_to_gray(&rgba, w, h, 4, false).unwrap();
        let fast_bgra_gray = color_buffer_to_gray(&bgra, w, h, 4, true).unwrap();
        for (a, b) in fast_rgb_gray.as_raw().iter().zip(&expected_bt601) {
            assert!((*a as i32 - *b as i32).abs() <= 1);
        }
        assert_eq!(fast_rgb_gray.as_raw(), fast_bgr_gray.as_raw());
        assert_eq!(fast_rgb_gray.as_raw(), fast_rgba_gray.as_raw());
        assert_eq!(fast_rgb_gray.as_raw(), fast_bgra_gray.as_raw());

        // Verify exact detection parity across all four layouts
        let m_rgb = detect_raw_rgb(&rgb, w, h, &params).unwrap();
        let m_bgr = detect_raw_bgr(&bgr, w, h, &params).unwrap();
        let m_rgba = detect_raw_rgba(&rgba, w, h, &params).unwrap();
        let m_bgra = detect_raw_bgra(&bgra, w, h, &params).unwrap();
        assert_eq!(m_rgb, m_bgr);
        assert_eq!(m_rgb, m_rgba);
        assert_eq!(m_rgb, m_bgra);
        assert_eq!(m_rgb.iter().find(|m| m.is_reliable()).unwrap().id, Some(3));
    }

    #[test]
    fn detector_reuses_validated_params_and_bank() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);
        let bank = MarkerBank::new(3).unwrap();

        let detector = Detector::new(params.clone()).unwrap();
        assert_eq!(detector.params(), &params);
        assert_eq!(detector.bank(), &bank);

        let detector_bank = Detector::with_bank(params.clone(), bank).unwrap();
        let expected = detect(&gray, &params).unwrap();
        assert_eq!(detector.detect(&gray).unwrap(), expected);
        assert_eq!(detector_bank.detect(&gray).unwrap(), expected);

        let dyn_img = image::DynamicImage::ImageLuma8(gray.clone());
        assert_eq!(detector.detect_image(&dyn_img).unwrap(), expected);

        let w = gray.width();
        let h = gray.height();
        assert_eq!(
            detector
                .detect_raw_gray(gray.as_raw(), w, h, w as usize)
                .unwrap(),
            expected
        );

        let rgb: Vec<u8> = gray.as_raw().iter().flat_map(|&g| [g, g, g]).collect();
        let rgba: Vec<u8> = gray.as_raw().iter().flat_map(|&g| [g, g, g, 255]).collect();
        assert_eq!(detector.detect_raw_rgb(&rgb, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_bgr(&rgb, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_rgba(&rgba, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_bgra(&rgba, w, h).unwrap(), expected);

        let batch = detector.detect_batch(&[&gray, &gray]).unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].as_ref().unwrap(), &expected);
        assert_eq!(batch[1].as_ref().unwrap(), &expected);

        assert!(Detector::new(Params::new(5)).is_err());
    }

    #[test]
    fn edge_case_images_are_handled_cleanly() {
        let params = Params::three_crowns().with_layers(1);

        // Empty (0x0) image returns InvalidImage.
        let empty = image::GrayImage::new(0, 0);
        assert!(matches!(
            detect(&empty, &params),
            Err(CctagError::InvalidImage(_))
        ));

        // 1x1 image returns Ok(empty) or InvalidImage without panicking.
        let tiny = image::GrayImage::from_pixel(1, 1, image::Luma([128]));
        let _ = detect(&tiny, &params);

        // Uniform 64x64 image returns no markers without panicking.
        let uniform = image::GrayImage::from_pixel(64, 64, image::Luma([128]));
        assert!(detect(&uniform, &params).unwrap().is_empty());

        // Oversized dimensions are rejected immediately without allocating.
        let over = MAX_IMAGE_DIMENSION + 1;
        assert!(matches!(
            validate_image_dimensions(over, 16),
            Err(CctagError::InvalidImage(_))
        ));
        assert!(matches!(
            validate_image_dimensions(16, over),
            Err(CctagError::InvalidImage(_))
        ));
        assert!(matches!(
            detect_raw_gray(&[], over, 16, over as usize, &params),
            Err(CctagError::InvalidImage(_))
        ));
        assert!(matches!(
            color_buffer_to_gray(&[], 16, over, 3, false),
            Err(CctagError::InvalidImage(_))
        ));
        assert!(validate_image_dimensions(MAX_IMAGE_DIMENSION, MAX_IMAGE_DIMENSION).is_ok());
    }
}
