//! C ABI bindings for `cctag-core`.
//!
//! All `unsafe` code is strictly confined to this crate. Every exported
//! `extern "C"` function validates pointer arguments and catches Rust panics
//! with `std::panic::catch_unwind` so unwinding never crosses the FFI
//! boundary.

use std::ffi::CString;
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;

use cctag_core::{
    detect_raw_bgr, detect_raw_gray, detect_raw_rgb, CctagError, DetectedMarker, DetectionStatus,
    Detector, Params, MAX_IMAGE_DIMENSION,
};

static VERSION_CSTR: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

/// Built-in preset: balanced default configuration for general-purpose detection.
pub const CCTAG_PRESET_DEFAULT: i32 = 0;
/// Built-in preset: extra pyramid layers for large markers occupying a wide fraction of the image.
pub const CCTAG_PRESET_LARGE_MARKERS: i32 = 1;
/// Built-in preset: lower Canny and voting thresholds for low-contrast or dimly lit images.
pub const CCTAG_PRESET_LOW_CONTRAST: i32 = 2;
/// Built-in preset: geometric localization only (skips crown-ratio identification).
pub const CCTAG_PRESET_LOCALIZE_ONLY: i32 = 3;

/// Status code returned by `cctag_*` FFI functions.
#[repr(i32)]
#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CctagStatus {
    /// Operation completed successfully.
    CCTAG_OK = 0,
    /// A required pointer argument was `NULL`.
    CCTAG_ERR_NULL_POINTER = 1,
    /// Invalid image dimensions, stride, or buffer size.
    CCTAG_ERR_INVALID_IMAGE = 2,
    /// Marker bank error.
    CCTAG_ERR_BANK = 3,
    /// Ellipse fitting error.
    CCTAG_ERR_ELLIPSE_FITTING = 4,
    /// Marker identification error.
    CCTAG_ERR_IDENTIFICATION = 5,
    /// I/O error.
    CCTAG_ERR_IO = 6,
    /// Invalid detection configuration (e.g. unsupported `n_crowns`).
    CCTAG_ERR_CONFIG = 7,
    /// A Rust panic was caught at the FFI boundary.
    CCTAG_ERR_PANIC = 8,
    /// Internal or unrecognized error variant.
    CCTAG_ERR_INTERNAL = 9,
}

/// Classification status of a detected marker candidate.
#[repr(i32)]
#[allow(non_camel_case_types)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CctagDetectionStatus {
    /// Reliably identified marker.
    CCTAG_STATUS_RELIABLE = 0,
    /// Geometrically localized, but identification did not succeed.
    CCTAG_STATUS_UNIDENTIFIED = 1,
    /// No radial cuts could be selected during identification.
    CCTAG_STATUS_NO_SELECTED_CUTS = 2,
    /// Rejected by geometric validation checks.
    CCTAG_STATUS_REJECTED = 3,
    /// Unrecognized future status variant.
    CCTAG_STATUS_UNKNOWN = 4,
}

/// Tunable detection parameters passed to `cctag_detector_new()`.
///
/// Initialize with `cctag_params_default()` or `cctag_params_preset()` before
/// adjusting individual fields so forward-compatible defaults are preserved.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CctagParams {
    /// Number of concentric crowns (3 or 4).
    pub n_crowns: usize,
    /// Worker thread count (0 = automatic / all CPU cores, >= 1 = fixed).
    pub num_threads: usize,
    /// Total number of pyramid layers to build.
    pub number_of_multires_layers: usize,
    /// Number of pyramid layers to process for detection.
    pub number_of_processed_multires_layers: usize,
    /// Lower hysteresis threshold for Canny edge detection.
    pub canny_thr_low: f32,
    /// Upper hysteresis threshold for Canny edge detection.
    pub canny_thr_high: f32,
    /// Minimum gradient magnitude required to cast a vote.
    pub thr_gradient_mag_in_vote: i32,
    /// Whether to run crown-ratio identification (false = localize only).
    pub do_identification: bool,
}

/// Canonical ellipse parameters (`a >= b > 0`, `angle` in `(-pi/2, pi/2]`).
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct CctagEllipse {
    /// Ellipse center X coordinate (pixels).
    pub cx: f32,
    /// Ellipse center Y coordinate (pixels).
    pub cy: f32,
    /// Semi-major axis length (pixels).
    pub a: f32,
    /// Semi-minor axis length (pixels).
    pub b: f32,
    /// Orientation angle of the semi-major axis (radians).
    pub angle: f32,
}

/// Flat C representation of a detected CCTag marker.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CctagMarker {
    /// `true` if `id` is valid; `false` if the marker could not be identified.
    pub has_id: bool,
    /// 0-based marker bank ID when `has_id` is `true` (0 otherwise).
    pub id: usize,
    /// Estimated subpixel image center X coordinate (pixels).
    pub cx: f32,
    /// Estimated subpixel image center Y coordinate (pixels).
    pub cy: f32,
    /// Detection quality score.
    pub quality: f32,
    /// Pyramid layer index where the marker was detected.
    pub pyramid_level: usize,
    /// Scale factor between `pyramid_level` and the input image.
    pub scale: f32,
    /// Classification status of the candidate.
    pub status: CctagDetectionStatus,
    /// `true` if `outer_ellipse` is populated; `false` if unavailable.
    pub has_outer_ellipse: bool,
    /// Outermost ellipse (zero-initialized when `has_outer_ellipse` is `false`).
    pub outer_ellipse: CctagEllipse,
    /// Image-to-marker-plane homography in row-major order.
    pub homography: [f32; 9],
}

/// Result buffer populated by `cctag_detect_*()` and `cctag_detector_detect_*()`.
///
/// Always release with `cctag_result_free()` once finished, even if a call
/// returned an error status (in case `error_message` was allocated).
///
/// @warning Passing an already-populated `CctagResult` to a detection function
/// without calling `cctag_result_free()` first overwrites its fields and leaks
/// any previously allocated `markers` / `error_message` buffers.
#[repr(C)]
#[derive(Debug)]
pub struct CctagResult {
    /// Heap-allocated array of `len` markers (`NULL` when empty or on error).
    pub markers: *mut CctagMarker,
    /// Number of valid elements in `markers`.
    pub len: usize,
    /// Optional NUL-terminated UTF-8 error message (`NULL` on success).
    pub error_message: *mut c_char,
}

impl Default for CctagResult {
    fn default() -> Self {
        Self {
            markers: ptr::null_mut(),
            len: 0,
            error_message: ptr::null_mut(),
        }
    }
}

/// Opaque reusable detector handle holding validated parameters and a preloaded marker bank.
///
/// Create with `cctag_detector_new()` and release with `cctag_detector_free()`.
/// Concurrent read-only calls to `cctag_detector_detect_*()` on the same detector
/// are thread-safe.
pub struct CctagDetector {
    inner: Detector,
}

fn from_core_params(p: &Params) -> CctagParams {
    CctagParams {
        n_crowns: p.n_crowns,
        num_threads: p.num_threads.unwrap_or(0),
        number_of_multires_layers: p.number_of_multires_layers,
        number_of_processed_multires_layers: p.number_of_processed_multires_layers,
        canny_thr_low: p.canny_thr_low,
        canny_thr_high: p.canny_thr_high,
        thr_gradient_mag_in_vote: p.thr_gradient_mag_in_vote,
        do_identification: p.do_identification,
    }
}

fn to_core_params(p: &CctagParams) -> Params {
    let mut core = Params::new(p.n_crowns);
    core.num_threads = if p.num_threads == 0 {
        None
    } else {
        Some(p.num_threads)
    };
    core.number_of_multires_layers = p.number_of_multires_layers;
    core.number_of_processed_multires_layers = p.number_of_processed_multires_layers;
    core.canny_thr_low = p.canny_thr_low;
    core.canny_thr_high = p.canny_thr_high;
    core.thr_gradient_mag_in_vote = p.thr_gradient_mag_in_vote;
    core.do_identification = p.do_identification;
    core
}

fn map_status(status: DetectionStatus) -> CctagDetectionStatus {
    match status {
        DetectionStatus::Reliable => CctagDetectionStatus::CCTAG_STATUS_RELIABLE,
        DetectionStatus::Unidentified => CctagDetectionStatus::CCTAG_STATUS_UNIDENTIFIED,
        DetectionStatus::NoSelectedCuts => CctagDetectionStatus::CCTAG_STATUS_NO_SELECTED_CUTS,
        DetectionStatus::Rejected => CctagDetectionStatus::CCTAG_STATUS_REJECTED,
        _ => CctagDetectionStatus::CCTAG_STATUS_UNKNOWN,
    }
}

fn map_error(err: CctagError) -> (CctagStatus, String) {
    let message = err.to_string();
    let code = match err {
        CctagError::InvalidImage(_) => CctagStatus::CCTAG_ERR_INVALID_IMAGE,
        CctagError::Bank(_) => CctagStatus::CCTAG_ERR_BANK,
        CctagError::EllipseFitting(_) => CctagStatus::CCTAG_ERR_ELLIPSE_FITTING,
        CctagError::Identification(_) => CctagStatus::CCTAG_ERR_IDENTIFICATION,
        CctagError::Io(_) => CctagStatus::CCTAG_ERR_IO,
        CctagError::Config(_) => CctagStatus::CCTAG_ERR_CONFIG,
        _ => CctagStatus::CCTAG_ERR_INTERNAL,
    };
    (code, message)
}

fn to_c_marker(m: DetectedMarker) -> CctagMarker {
    let (has_outer_ellipse, outer_ellipse) = match m.outer_ellipse() {
        Some(e) => (
            true,
            CctagEllipse {
                cx: e.center.x,
                cy: e.center.y,
                a: e.a,
                b: e.b,
                angle: e.angle,
            },
        ),
        None => (false, CctagEllipse::default()),
    };

    CctagMarker {
        has_id: m.id.is_some(),
        id: m.id.unwrap_or(0),
        cx: m.center.x,
        cy: m.center.y,
        quality: m.quality,
        pyramid_level: m.pyramid_level,
        scale: m.scale,
        status: map_status(m.status),
        has_outer_ellipse,
        outer_ellipse,
        homography: m.homography,
    }
}

fn make_error_cstr(message: &str) -> *mut c_char {
    // Replace any interior NUL bytes so CString creation never fails.
    let sanitized = message.replace('\0', " ");
    CString::new(sanitized)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
}

unsafe fn write_error(out_result: *mut CctagResult, status: CctagStatus, msg: &str) -> CctagStatus {
    if !out_result.is_null() {
        *out_result = CctagResult {
            markers: ptr::null_mut(),
            len: 0,
            error_message: make_error_cstr(msg),
        };
    }
    status
}

unsafe fn write_markers(out_result: *mut CctagResult, markers: Vec<DetectedMarker>) {
    if markers.is_empty() {
        *out_result = CctagResult::default();
        return;
    }
    let mut boxed: Box<[CctagMarker]> = markers
        .into_iter()
        .map(to_c_marker)
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let len = boxed.len();
    let ptr = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    *out_result = CctagResult {
        markers: ptr,
        len,
        error_message: ptr::null_mut(),
    };
}

fn validate_dimensions(width: u32, height: u32) -> Result<(usize, usize), String> {
    if width == 0 || height == 0 {
        return Err("image dimensions must be non-zero".to_string());
    }
    if width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return Err(format!(
            "image dimensions ({width}x{height}) exceed maximum supported size ({MAX_IMAGE_DIMENSION}x{MAX_IMAGE_DIMENSION})"
        ));
    }
    Ok((width as usize, height as usize))
}

fn checked_color_strided_len(
    width: u32,
    height: u32,
    stride: usize,
    channels: usize,
) -> Result<usize, String> {
    let (w, h) = validate_dimensions(width, height)?;
    let row_bytes = w
        .checked_mul(channels)
        .ok_or_else(|| "image row size overflow".to_string())?;
    if stride < row_bytes {
        return Err(format!(
            "stride ({stride}) is smaller than image row width in bytes ({row_bytes})"
        ));
    }
    let len = (h - 1)
        .checked_mul(stride)
        .and_then(|off| off.checked_add(row_bytes))
        .ok_or_else(|| "image buffer size overflow".to_string())?;
    if len > isize::MAX as usize {
        return Err("image buffer size exceeds addressable limit".to_string());
    }
    Ok(len)
}

fn checked_gray_len(width: u32, height: u32, stride: usize) -> Result<usize, String> {
    checked_color_strided_len(width, height, stride, 1)
}

fn checked_rgb_len(width: u32, height: u32) -> Result<usize, String> {
    let (w, h) = validate_dimensions(width, height)?;
    let len = w
        .checked_mul(h)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| "image buffer size overflow".to_string())?;
    if len > isize::MAX as usize {
        return Err("image buffer size exceeds addressable limit".to_string());
    }
    Ok(len)
}

/// Converts a strided RGB24 or BGR24 buffer directly into a packed BT.601 grayscale
/// buffer without allocating an intermediate packed color copy.
fn strided_rgb_to_gray(buf: &[u8], width: u32, height: u32, stride: usize, bgr: bool) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let row_bytes = w * 3;
    let mut gray = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * stride..y * stride + row_bytes];
        for px in row.chunks_exact(3) {
            let (r, g, b) = if bgr {
                (px[2], px[1], px[0])
            } else {
                (px[0], px[1], px[2])
            };
            let luma =
                ((19_595 * r as u32 + 38_470 * g as u32 + 7_471 * b as u32 + 32_768) >> 16) as u8;
            gray.push(luma);
        }
    }
    gray
}

fn format_panic(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        format!("panic in cctag-c: {s}")
    } else if let Some(s) = payload.downcast_ref::<String>() {
        format!("panic in cctag-c: {s}")
    } else {
        "panic in cctag-c".to_string()
    }
}

unsafe fn run_ffi<F>(out_result: *mut CctagResult, f: F) -> CctagStatus
where
    F: FnOnce() -> Result<Vec<DetectedMarker>, (CctagStatus, String)>,
{
    if out_result.is_null() {
        return CctagStatus::CCTAG_ERR_NULL_POINTER;
    }
    *out_result = CctagResult::default();

    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(markers)) => {
            write_markers(out_result, markers);
            CctagStatus::CCTAG_OK
        }
        Ok(Err((status, msg))) => write_error(out_result, status, &msg),
        Err(payload) => write_error(
            out_result,
            CctagStatus::CCTAG_ERR_PANIC,
            &format_panic(payload),
        ),
    }
}

/// Returns a static NUL-terminated UTF-8 string containing the `cctag-c` version.
///
/// The returned pointer is valid for the entire lifetime of the process and
/// must NOT be freed by the caller.
#[no_mangle]
pub extern "C" fn cctag_version() -> *const c_char {
    VERSION_CSTR.as_ptr() as *const c_char
}

/// Returns the default detection parameters for `n_crowns` (3 or 4).
#[no_mangle]
pub extern "C" fn cctag_params_default(n_crowns: usize) -> CctagParams {
    from_core_params(&Params::new(n_crowns))
}

/// Returns detection parameters initialized from a built-in `CCTAG_PRESET_*` constant
/// for `n_crowns` (3 or 4).
///
/// Unrecognized `preset` values safely fall back to `CCTAG_PRESET_DEFAULT`.
#[no_mangle]
pub extern "C" fn cctag_params_preset(preset: i32, n_crowns: usize) -> CctagParams {
    let p = match preset {
        CCTAG_PRESET_LARGE_MARKERS => Params::for_large_markers(n_crowns),
        CCTAG_PRESET_LOW_CONTRAST => Params::for_low_contrast(n_crowns),
        CCTAG_PRESET_LOCALIZE_ONLY => Params::localize_only(n_crowns),
        _ => Params::new(n_crowns),
    };
    from_core_params(&p)
}

/// Creates a reusable `CctagDetector` holding validated `params` and a preloaded marker bank.
///
/// Release the returned handle with `cctag_detector_free()`.
///
/// @param params       Non-null pointer to an initialized `CctagParams`.
/// @param out_detector Non-null `CctagDetector **` set to the created handle on success,
///                     or `NULL` on error.
///
/// # Safety
///
/// - `params` must be a valid, readable pointer to a `CctagParams`.
/// - `out_detector` must be a valid, writable `CctagDetector **`.
#[no_mangle]
pub unsafe extern "C" fn cctag_detector_new(
    params: *const CctagParams,
    out_detector: *mut *mut CctagDetector,
) -> CctagStatus {
    if out_detector.is_null() {
        return CctagStatus::CCTAG_ERR_NULL_POINTER;
    }
    *out_detector = ptr::null_mut();

    if params.is_null() {
        return CctagStatus::CCTAG_ERR_NULL_POINTER;
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let core_params = to_core_params(&*params);
        Detector::new(core_params).map_err(|e| map_error(e).0)
    }));

    match outcome {
        Ok(Ok(inner)) => {
            *out_detector = Box::into_raw(Box::new(CctagDetector { inner }));
            CctagStatus::CCTAG_OK
        }
        Ok(Err(code)) => code,
        Err(_) => CctagStatus::CCTAG_ERR_PANIC,
    }
}

/// Releases a `CctagDetector` created by `cctag_detector_new()`.
///
/// Passing `NULL` is a safe no-op.
///
/// # Safety
///
/// If non-null, `detector` must have been returned by `cctag_detector_new()` and
/// must not be freed more than once.
#[no_mangle]
pub unsafe extern "C" fn cctag_detector_free(detector: *mut CctagDetector) {
    if detector.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        drop(Box::from_raw(detector));
    }));
}

/// Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`
/// using a reusable `CctagDetector`.
///
/// @param detector   Non-null handle returned by `cctag_detector_new()`.
/// @param data       Non-null pointer readable for `(height - 1) * stride + width` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width`).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detector_detect_gray(
    detector: *const CctagDetector,
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if detector.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "detector pointer must not be null".to_string(),
            ));
        }
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_gray_len(width, height, stride)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        (*detector)
            .inner
            .detect_raw_gray(buf, width, height, stride)
            .map_err(map_error)
    })
}

/// Detects CCTag markers in a strided RGB24 buffer (`stride` in bytes per row,
/// `>= width * 3`) using a reusable `CctagDetector`.
///
/// @param detector   Non-null handle returned by `cctag_detector_new()`.
/// @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width * 3`).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detector_detect_rgb(
    detector: *const CctagDetector,
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if detector.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "detector pointer must not be null".to_string(),
            ));
        }
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_color_strided_len(width, height, stride, 3)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let det = &(*detector).inner;
        if stride == width as usize * 3 {
            det.detect_raw_rgb(buf, width, height).map_err(map_error)
        } else {
            let gray = strided_rgb_to_gray(buf, width, height, stride, false);
            det.detect_raw_gray(&gray, width, height, width as usize)
                .map_err(map_error)
        }
    })
}

/// Detects CCTag markers in a strided BGR24 buffer (OpenCV order, `stride` in bytes
/// per row, `>= width * 3`) using a reusable `CctagDetector`.
///
/// @param detector   Non-null handle returned by `cctag_detector_new()`.
/// @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width * 3`).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detector_detect_bgr(
    detector: *const CctagDetector,
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if detector.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "detector pointer must not be null".to_string(),
            ));
        }
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_color_strided_len(width, height, stride, 3)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let det = &(*detector).inner;
        if stride == width as usize * 3 {
            det.detect_raw_bgr(buf, width, height).map_err(map_error)
        } else {
            let gray = strided_rgb_to_gray(buf, width, height, stride, true);
            det.detect_raw_gray(&gray, width, height, width as usize)
                .map_err(map_error)
        }
    })
}

/// Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`.
///
/// @param data       Non-null pointer readable for `(height - 1) * stride + width` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width`).
/// @param n_crowns   Number of concentric crowns (3 or 4).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detect_gray(
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    n_crowns: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_gray_len(width, height, stride)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let params = Params::new(n_crowns);
        detect_raw_gray(buf, width, height, stride, &params).map_err(map_error)
    })
}

/// Detects CCTag markers in a packed RGB24 buffer (`width * height * 3` bytes).
///
/// @param data       Non-null pointer readable for `width * height * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param n_crowns   Number of concentric crowns (3 or 4).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detect_rgb(
    data: *const u8,
    width: u32,
    height: u32,
    n_crowns: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_rgb_len(width, height)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let params = Params::new(n_crowns);
        detect_raw_rgb(buf, width, height, &params).map_err(map_error)
    })
}

/// Detects CCTag markers in a packed BGR24 buffer (`width * height * 3` bytes, OpenCV order).
///
/// @param data       Non-null pointer readable for `width * height * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param n_crowns   Number of concentric crowns (3 or 4).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detect_bgr(
    data: *const u8,
    width: u32,
    height: u32,
    n_crowns: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_rgb_len(width, height)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let params = Params::new(n_crowns);
        detect_raw_bgr(buf, width, height, &params).map_err(map_error)
    })
}

/// Detects CCTag markers in a strided RGB24 buffer (`stride` in bytes per row, `>= width * 3`).
///
/// @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width * 3`).
/// @param n_crowns   Number of concentric crowns (3 or 4).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detect_rgb_strided(
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    n_crowns: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_color_strided_len(width, height, stride, 3)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let params = Params::new(n_crowns);
        if stride == width as usize * 3 {
            detect_raw_rgb(buf, width, height, &params).map_err(map_error)
        } else {
            let gray = strided_rgb_to_gray(buf, width, height, stride, false);
            detect_raw_gray(&gray, width, height, width as usize, &params).map_err(map_error)
        }
    })
}

/// Detects CCTag markers in a strided BGR24 buffer (OpenCV order, `stride` in bytes
/// per row, `>= width * 3`).
///
/// @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
/// @param width      Image width in pixels (1..=32768).
/// @param height     Image height in pixels (1..=32768).
/// @param stride     Row pitch in bytes (`>= width * 3`).
/// @param n_crowns   Number of concentric crowns (3 or 4).
/// @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
///
/// # Safety
///
/// Caller must ensure pointer validity and buffer bounds match the documented contract.
#[no_mangle]
pub unsafe extern "C" fn cctag_detect_bgr_strided(
    data: *const u8,
    width: u32,
    height: u32,
    stride: usize,
    n_crowns: usize,
    out_result: *mut CctagResult,
) -> CctagStatus {
    run_ffi(out_result, || {
        if data.is_null() {
            return Err((
                CctagStatus::CCTAG_ERR_NULL_POINTER,
                "data pointer must not be null".to_string(),
            ));
        }
        let len = checked_color_strided_len(width, height, stride, 3)
            .map_err(|msg| (CctagStatus::CCTAG_ERR_INVALID_IMAGE, msg))?;
        let buf = slice::from_raw_parts(data, len);
        let params = Params::new(n_crowns);
        if stride == width as usize * 3 {
            detect_raw_bgr(buf, width, height, &params).map_err(map_error)
        } else {
            let gray = strided_rgb_to_gray(buf, width, height, stride, true);
            detect_raw_gray(&gray, width, height, width as usize, &params).map_err(map_error)
        }
    })
}

/// Releases all heap memory owned by `result` and resets its fields to null/zero.
///
/// Passing `NULL` or calling this function multiple times on the same
/// `CctagResult` is a safe no-op.
///
/// # Safety
///
/// If non-null, `result` must point to a `CctagResult` initialized by one of
/// the `cctag_detect_*()` / `cctag_detector_detect_*()` functions or zero-initialized.
#[no_mangle]
pub unsafe extern "C" fn cctag_result_free(result: *mut CctagResult) {
    if result.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let res = &mut *result;
        if !res.markers.is_null() && res.len > 0 {
            let slice_ptr = ptr::slice_from_raw_parts_mut(res.markers, res.len);
            drop(Box::from_raw(slice_ptr));
        }
        res.markers = ptr::null_mut();
        res.len = 0;

        if !res.error_message.is_null() {
            drop(CString::from_raw(res.error_message));
            res.error_message = ptr::null_mut();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    use cctag_core::render_marker_gray;

    fn make_tinted_strided_color(
        gray: &[u8],
        width: usize,
        height: usize,
        stride: usize,
        bgr: bool,
    ) -> Vec<u8> {
        let mut buf = vec![0xA5u8; height * stride];
        for y in 0..height {
            for x in 0..width {
                let g = gray[y * width + x];
                let r = g;
                let gr = (g as f32 * 0.90) as u8;
                let b = (g as f32 * 0.55) as u8;
                let off = y * stride + x * 3;
                if bgr {
                    buf[off] = b;
                    buf[off + 1] = gr;
                    buf[off + 2] = r;
                } else {
                    buf[off] = r;
                    buf[off + 1] = gr;
                    buf[off + 2] = b;
                }
            }
        }
        buf
    }

    #[test]
    fn version_returns_valid_cstr() {
        let ptr = cctag_version();
        assert!(!ptr.is_null());
        let ver = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap();
        assert_eq!(ver, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn params_default_and_presets_work() {
        let def = cctag_params_default(3);
        assert_eq!(def.n_crowns, 3);
        assert_eq!(def.num_threads, 0);
        assert!(def.do_identification);

        let def_p = cctag_params_preset(CCTAG_PRESET_DEFAULT, 4);
        assert_eq!(def_p, cctag_params_default(4));

        let large = cctag_params_preset(CCTAG_PRESET_LARGE_MARKERS, 3);
        assert_eq!(large.number_of_multires_layers, 5);
        assert_eq!(large.number_of_processed_multires_layers, 5);

        let low_c = cctag_params_preset(CCTAG_PRESET_LOW_CONTRAST, 3);
        assert!((low_c.canny_thr_low - 0.005).abs() < 1e-6);
        assert!((low_c.canny_thr_high - 0.02).abs() < 1e-6);
        assert_eq!(low_c.thr_gradient_mag_in_vote, 1200);

        let loc = cctag_params_preset(CCTAG_PRESET_LOCALIZE_ONLY, 3);
        assert!(!loc.do_identification);

        // Out-of-range / unknown preset values must fall back safely without UB.
        for unknown in [-1, 99, i32::MAX] {
            assert_eq!(cctag_params_preset(unknown, 3), cctag_params_default(3));
            assert_eq!(cctag_params_preset(unknown, 4), cctag_params_default(4));
        }
    }

    #[test]
    fn preset_localize_only_skips_identification() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let mut params = cctag_params_preset(CCTAG_PRESET_LOCALIZE_ONLY, 3);
        params.num_threads = 1;

        let mut det: *mut CctagDetector = ptr::null_mut();
        let mut res = CctagResult::default();
        unsafe {
            assert_eq!(cctag_detector_new(&params, &mut det), CctagStatus::CCTAG_OK);
            assert_eq!(
                cctag_detector_detect_gray(
                    det,
                    gray.as_raw().as_ptr(),
                    gray.width(),
                    gray.height(),
                    gray.width() as usize,
                    &mut res
                ),
                CctagStatus::CCTAG_OK
            );
            assert!(res.len >= 1);
            let markers = slice::from_raw_parts(res.markers, res.len);
            assert!(markers.iter().all(|m| !m.has_id));
            assert!(markers
                .iter()
                .all(|m| m.status != CctagDetectionStatus::CCTAG_STATUS_RELIABLE));
            cctag_result_free(&mut res);
            cctag_detector_free(det);
        }
    }

    #[test]
    fn detect_gray_rgb_bgr_find_synthetic_marker() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let w = gray.width();
        let h = gray.height();

        // Grayscale detection
        let mut gray_res = CctagResult::default();
        let status = unsafe {
            cctag_detect_gray(gray.as_raw().as_ptr(), w, h, w as usize, 3, &mut gray_res)
        };
        assert_eq!(status, CctagStatus::CCTAG_OK);
        assert!(gray_res.error_message.is_null());
        assert!(gray_res.len >= 1);
        let markers = unsafe { slice::from_raw_parts(gray_res.markers, gray_res.len) };
        let reliable = markers
            .iter()
            .find(|m| m.status == CctagDetectionStatus::CCTAG_STATUS_RELIABLE)
            .expect("expected reliable marker");
        assert!(reliable.has_id);
        assert_eq!(reliable.id, 5);
        assert!(reliable.has_outer_ellipse);
        assert!((reliable.cx - w as f32 * 0.5).abs() < 2.0);
        assert!((reliable.cy - h as f32 * 0.5).abs() < 2.0);
        assert!(reliable.outer_ellipse.a > 20.0);

        let gray_copy = *reliable;
        unsafe {
            cctag_result_free(&mut gray_res);
            assert!(gray_res.markers.is_null());
            assert_eq!(gray_res.len, 0);
            assert!(gray_res.error_message.is_null());
            // Double-free must be a safe no-op.
            cctag_result_free(&mut gray_res);
        }

        // RGB24 and BGR24 detection
        let rgb: Vec<u8> = gray.as_raw().iter().flat_map(|&g| [g, g, g]).collect();
        let mut rgb_res = CctagResult::default();
        let mut bgr_res = CctagResult::default();
        unsafe {
            assert_eq!(
                cctag_detect_rgb(rgb.as_ptr(), w, h, 3, &mut rgb_res),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detect_bgr(rgb.as_ptr(), w, h, 3, &mut bgr_res),
                CctagStatus::CCTAG_OK
            );
            let rgb_m = slice::from_raw_parts(rgb_res.markers, rgb_res.len)
                .iter()
                .find(|m| m.status == CctagDetectionStatus::CCTAG_STATUS_RELIABLE)
                .unwrap();
            let bgr_m = slice::from_raw_parts(bgr_res.markers, bgr_res.len)
                .iter()
                .find(|m| m.status == CctagDetectionStatus::CCTAG_STATUS_RELIABLE)
                .unwrap();
            assert_eq!(rgb_m.id, gray_copy.id);
            assert_eq!(bgr_m.id, gray_copy.id);
            assert!(rgb_m.has_outer_ellipse);
            assert!(bgr_m.has_outer_ellipse);
            assert_eq!(rgb_m.cx, bgr_m.cx);
            assert_eq!(rgb_m.cy, bgr_m.cy);
            cctag_result_free(&mut rgb_res);
            cctag_result_free(&mut bgr_res);
        }
    }

    #[test]
    fn detector_and_strided_color_buffers_match() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let w = gray.width();
        let h = gray.height();
        let gray_stride = w as usize + 19;
        let mut gray_padded = vec![0x5Au8; h as usize * gray_stride];
        for y in 0..h as usize {
            gray_padded[y * gray_stride..y * gray_stride + w as usize]
                .copy_from_slice(&gray.as_raw()[y * w as usize..(y + 1) * w as usize]);
        }

        let packed_stride = w as usize * 3;
        let color_stride = packed_stride + 23;
        let rgb_packed =
            make_tinted_strided_color(gray.as_raw(), w as usize, h as usize, packed_stride, false);
        let bgr_packed =
            make_tinted_strided_color(gray.as_raw(), w as usize, h as usize, packed_stride, true);
        let rgb_padded =
            make_tinted_strided_color(gray.as_raw(), w as usize, h as usize, color_stride, false);
        let bgr_padded =
            make_tinted_strided_color(gray.as_raw(), w as usize, h as usize, color_stride, true);

        let mut params = cctag_params_default(3);
        params.num_threads = 1;

        let mut det: *mut CctagDetector = ptr::null_mut();
        unsafe {
            assert_eq!(cctag_detector_new(&params, &mut det), CctagStatus::CCTAG_OK);
            assert!(!det.is_null());

            let mut r_gray = CctagResult::default();
            let mut r_rgb_packed = CctagResult::default();
            let mut r_bgr_packed = CctagResult::default();
            let mut r_rgb = CctagResult::default();
            let mut r_bgr = CctagResult::default();
            let mut r_rgb_one = CctagResult::default();
            let mut r_bgr_one = CctagResult::default();

            assert_eq!(
                cctag_detector_detect_gray(
                    det,
                    gray_padded.as_ptr(),
                    w,
                    h,
                    gray_stride,
                    &mut r_gray
                ),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detector_detect_rgb(
                    det,
                    rgb_packed.as_ptr(),
                    w,
                    h,
                    packed_stride,
                    &mut r_rgb_packed
                ),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detector_detect_bgr(
                    det,
                    bgr_packed.as_ptr(),
                    w,
                    h,
                    packed_stride,
                    &mut r_bgr_packed
                ),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detector_detect_rgb(det, rgb_padded.as_ptr(), w, h, color_stride, &mut r_rgb),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detector_detect_bgr(det, bgr_padded.as_ptr(), w, h, color_stride, &mut r_bgr),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detect_rgb_strided(
                    rgb_padded.as_ptr(),
                    w,
                    h,
                    color_stride,
                    3,
                    &mut r_rgb_one
                ),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(
                cctag_detect_bgr_strided(
                    bgr_padded.as_ptr(),
                    w,
                    h,
                    color_stride,
                    3,
                    &mut r_bgr_one
                ),
                CctagStatus::CCTAG_OK
            );

            let reliable_of = |r: &CctagResult| {
                *slice::from_raw_parts(r.markers, r.len)
                    .iter()
                    .find(|m| m.status == CctagDetectionStatus::CCTAG_STATUS_RELIABLE)
                    .unwrap()
            };

            let m_gray = reliable_of(&r_gray);
            let m_rgb_packed = reliable_of(&r_rgb_packed);
            let m_bgr_packed = reliable_of(&r_bgr_packed);
            let m_rgb = reliable_of(&r_rgb);
            let m_bgr = reliable_of(&r_bgr);
            let m_rgb_one = reliable_of(&r_rgb_one);
            let m_bgr_one = reliable_of(&r_bgr_one);

            assert_eq!(m_gray.id, 5);
            assert!(m_gray.has_outer_ellipse);
            assert_eq!(m_rgb_packed, m_rgb);
            assert_eq!(m_bgr_packed, m_bgr);
            assert_eq!(m_rgb, m_bgr);
            assert_eq!(m_rgb, m_rgb_one);
            assert_eq!(m_bgr, m_bgr_one);

            // Stride smaller than width * 3 must be rejected cleanly.
            let mut r_err = CctagResult::default();
            assert_eq!(
                cctag_detect_rgb_strided(
                    rgb_padded.as_ptr(),
                    w,
                    h,
                    packed_stride - 1,
                    3,
                    &mut r_err
                ),
                CctagStatus::CCTAG_ERR_INVALID_IMAGE
            );
            assert!(!r_err.error_message.is_null());
            cctag_result_free(&mut r_err);

            assert_eq!(
                cctag_detector_detect_bgr(
                    det,
                    bgr_padded.as_ptr(),
                    w,
                    h,
                    w as usize * 2,
                    &mut r_err
                ),
                CctagStatus::CCTAG_ERR_INVALID_IMAGE
            );
            assert!(!r_err.error_message.is_null());
            cctag_result_free(&mut r_err);

            cctag_result_free(&mut r_gray);
            cctag_result_free(&mut r_rgb_packed);
            cctag_result_free(&mut r_bgr_packed);
            cctag_result_free(&mut r_rgb);
            cctag_result_free(&mut r_bgr);
            cctag_result_free(&mut r_rgb_one);
            cctag_result_free(&mut r_bgr_one);

            cctag_detector_free(det);
            cctag_detector_free(ptr::null_mut());
        }
    }

    #[test]
    fn oversized_zero_and_overflow_dimensions_are_rejected_without_alloc() {
        let one_byte = [0u8; 1];
        let over = MAX_IMAGE_DIMENSION + 1;
        let params = cctag_params_default(3);
        let mut det: *mut CctagDetector = ptr::null_mut();

        unsafe {
            assert_eq!(cctag_detector_new(&params, &mut det), CctagStatus::CCTAG_OK);
            let mut res = CctagResult::default();

            let check_err = |st: CctagStatus, r: &mut CctagResult| {
                assert_eq!(st, CctagStatus::CCTAG_ERR_INVALID_IMAGE);
                assert!(r.markers.is_null());
                assert_eq!(r.len, 0);
                assert!(!r.error_message.is_null());
                cctag_result_free(r);
            };

            // Oversized width and height on every entry point (must fail before allocation).
            for (w, h) in [(over, 16), (16, over), (0, 16), (16, 0)] {
                let gray_stride = w as usize;
                let color_stride = (w as usize).saturating_mul(3);
                check_err(
                    cctag_detect_gray(one_byte.as_ptr(), w, h, gray_stride, 3, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detect_rgb(one_byte.as_ptr(), w, h, 3, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detect_bgr(one_byte.as_ptr(), w, h, 3, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detect_rgb_strided(one_byte.as_ptr(), w, h, color_stride, 3, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detect_bgr_strided(one_byte.as_ptr(), w, h, color_stride, 3, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detector_detect_gray(det, one_byte.as_ptr(), w, h, gray_stride, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detector_detect_rgb(det, one_byte.as_ptr(), w, h, color_stride, &mut res),
                    &mut res,
                );
                check_err(
                    cctag_detector_detect_bgr(det, one_byte.as_ptr(), w, h, color_stride, &mut res),
                    &mut res,
                );
            }

            // Stride overflow (usize::MAX) must be rejected cleanly.
            check_err(
                cctag_detect_gray(one_byte.as_ptr(), 16, 16, usize::MAX, 3, &mut res),
                &mut res,
            );
            check_err(
                cctag_detect_rgb_strided(one_byte.as_ptr(), 16, 16, usize::MAX, 3, &mut res),
                &mut res,
            );
            check_err(
                cctag_detector_detect_bgr(det, one_byte.as_ptr(), 16, 16, usize::MAX, &mut res),
                &mut res,
            );

            cctag_detector_free(det);
        }
    }

    #[test]
    fn invalid_params_leave_detector_null() {
        let mut cases = Vec::new();

        let mut bad_crowns = cctag_params_default(5);
        bad_crowns.n_crowns = 5;
        cases.push(bad_crowns);

        let mut bad_canny = cctag_params_default(3);
        bad_canny.canny_thr_low = 0.05;
        bad_canny.canny_thr_high = 0.01;
        cases.push(bad_canny);

        let mut zero_layers = cctag_params_default(3);
        zero_layers.number_of_multires_layers = 0;
        cases.push(zero_layers);

        let mut proc_gt_total = cctag_params_default(3);
        proc_gt_total.number_of_multires_layers = 2;
        proc_gt_total.number_of_processed_multires_layers = 3;
        cases.push(proc_gt_total);

        for params in &cases {
            let mut det: *mut CctagDetector = ptr::null_mut();
            let status = unsafe { cctag_detector_new(params, &mut det) };
            assert_eq!(status, CctagStatus::CCTAG_ERR_CONFIG);
            assert!(det.is_null());
        }
    }

    #[test]
    fn result_reuse_across_sequential_calls() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let blank = vec![255u8; 64 * 64];
        let mut res = CctagResult::default();

        unsafe {
            // 1. Success with marker
            assert_eq!(
                cctag_detect_gray(
                    gray.as_raw().as_ptr(),
                    gray.width(),
                    gray.height(),
                    gray.width() as usize,
                    3,
                    &mut res
                ),
                CctagStatus::CCTAG_OK
            );
            assert!(res.len >= 1);
            assert!(res.error_message.is_null());
            cctag_result_free(&mut res);

            // 2. Success with blank image (0 markers)
            assert_eq!(
                cctag_detect_gray(blank.as_ptr(), 64, 64, 64, 3, &mut res),
                CctagStatus::CCTAG_OK
            );
            assert_eq!(res.len, 0);
            assert!(res.markers.is_null());
            assert!(res.error_message.is_null());
            cctag_result_free(&mut res);

            // 3. Error
            assert_eq!(
                cctag_detect_gray(blank.as_ptr(), 64, 64, 32, 3, &mut res),
                CctagStatus::CCTAG_ERR_INVALID_IMAGE
            );
            assert!(res.markers.is_null());
            assert!(!res.error_message.is_null());
            cctag_result_free(&mut res);

            // 4. Success again
            assert_eq!(
                cctag_detect_gray(
                    gray.as_raw().as_ptr(),
                    gray.width(),
                    gray.height(),
                    gray.width() as usize,
                    3,
                    &mut res
                ),
                CctagStatus::CCTAG_OK
            );
            assert!(res.len >= 1);
            assert!(res.error_message.is_null());
            cctag_result_free(&mut res);
        }
    }

    #[test]
    fn null_pointers_and_invalid_args_are_safe() {
        unsafe {
            // Null result pointer
            assert_eq!(
                cctag_detect_gray(ptr::null(), 16, 16, 16, 3, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert_eq!(
                cctag_detect_rgb(ptr::null(), 16, 16, 3, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert_eq!(
                cctag_detect_bgr(ptr::null(), 16, 16, 3, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert_eq!(
                cctag_detect_rgb_strided(ptr::null(), 16, 16, 48, 3, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert_eq!(
                cctag_detect_bgr_strided(ptr::null(), 16, 16, 48, 3, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            cctag_result_free(ptr::null_mut());

            // Detector creation error handling
            let mut det: *mut CctagDetector = ptr::null_mut();
            let valid_params = cctag_params_default(3);
            assert_eq!(
                cctag_detector_new(&valid_params, ptr::null_mut()),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert_eq!(
                cctag_detector_new(ptr::null(), &mut det),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert!(det.is_null());

            // Null detector passed to detect_*
            let dummy = vec![255u8; 32 * 32 * 3];
            let mut res = CctagResult::default();
            assert_eq!(
                cctag_detector_detect_gray(ptr::null(), dummy.as_ptr(), 32, 32, 32, &mut res),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            cctag_result_free(&mut res);
            assert_eq!(
                cctag_detector_detect_rgb(ptr::null(), dummy.as_ptr(), 32, 32, 96, &mut res),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            cctag_result_free(&mut res);
            assert_eq!(
                cctag_detector_detect_bgr(ptr::null(), dummy.as_ptr(), 32, 32, 96, &mut res),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            cctag_result_free(&mut res);

            // Null data pointer
            assert_eq!(
                cctag_detect_gray(ptr::null(), 16, 16, 16, 3, &mut res),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert!(!res.error_message.is_null());
            cctag_result_free(&mut res);
            assert!(res.error_message.is_null());

            // Invalid crown count
            assert_eq!(
                cctag_detect_gray(dummy.as_ptr(), 32, 32, 32, 5, &mut res),
                CctagStatus::CCTAG_ERR_CONFIG
            );
            assert!(!res.error_message.is_null());
            cctag_result_free(&mut res);

            // Stride smaller than width
            assert_eq!(
                cctag_detect_gray(dummy.as_ptr(), 32, 32, 16, 3, &mut res),
                CctagStatus::CCTAG_ERR_INVALID_IMAGE
            );
            assert!(!res.error_message.is_null());
            cctag_result_free(&mut res);
        }
    }
}
