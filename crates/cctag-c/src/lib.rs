//! C ABI bindings for [`cctag_core`].
//!
//! All `unsafe` code is strictly confined to this crate. Every exported
//! `extern "C"` function validates pointer arguments and catches Rust panics
//! with [`std::panic::catch_unwind`] so unwinding never crosses the FFI
//! boundary.

use std::ffi::CString;
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;

use cctag_core::{
    detect_raw_bgr, detect_raw_gray, detect_raw_rgb, CctagError, DetectedMarker, DetectionStatus,
    Params,
};

static VERSION_CSTR: &[u8] = concat!(env!("CARGO_PKG_VERSION"), "\0").as_bytes();

/// Status code returned by `cctag_*` FFI functions.
#[repr(C)]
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
#[repr(C)]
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
    /// 0-based marker bank ID when `has_id` is `true` (`0` otherwise).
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
    /// Outermost ellipse (zero-initialized if unavailable).
    pub outer_ellipse: CctagEllipse,
    /// Image-to-marker-plane homography in row-major order.
    pub homography: [f32; 9],
}

/// Result buffer populated by `cctag_detect_*`.
///
/// Always release with [`cctag_result_free`] once finished, even if a call
/// returned an error status (in case `error_message` was allocated).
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
    let outer_ellipse = m
        .outer_ellipse()
        .map(|e| CctagEllipse {
            cx: e.center.x,
            cy: e.center.y,
            a: e.a,
            b: e.b,
            angle: e.angle,
        })
        .unwrap_or_default();

    CctagMarker {
        has_id: m.id.is_some(),
        id: m.id.unwrap_or(0),
        cx: m.center.x,
        cy: m.center.y,
        quality: m.quality,
        pyramid_level: m.pyramid_level,
        scale: m.scale,
        status: map_status(m.status),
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

fn checked_gray_len(width: u32, height: u32, stride: usize) -> Result<usize, String> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Err("image dimensions must be non-zero".to_string());
    }
    if stride < w {
        return Err(format!(
            "stride ({stride}) is smaller than image width ({w})"
        ));
    }
    let len = (h - 1)
        .checked_mul(stride)
        .and_then(|off| off.checked_add(w))
        .ok_or_else(|| "image buffer size overflow".to_string())?;
    if len > isize::MAX as usize {
        return Err("image buffer size exceeds addressable limit".to_string());
    }
    Ok(len)
}

fn checked_rgb_len(width: u32, height: u32) -> Result<usize, String> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Err("image dimensions must be non-zero".to_string());
    }
    let len = w
        .checked_mul(h)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| "image buffer size overflow".to_string())?;
    if len > isize::MAX as usize {
        return Err("image buffer size exceeds addressable limit".to_string());
    }
    Ok(len)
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
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                format!("panic in cctag-c: {s}")
            } else if let Some(s) = payload.downcast_ref::<String>() {
                format!("panic in cctag-c: {s}")
            } else {
                "panic in cctag-c".to_string()
            };
            write_error(out_result, CctagStatus::CCTAG_ERR_PANIC, &msg)
        }
    }
}

/// Returns a static NUL-terminated UTF-8 string containing the `cctag-c` version.
///
/// The returned pointer is valid for the entire lifetime of the process and
/// must **not** be freed by the caller.
#[no_mangle]
pub extern "C" fn cctag_version() -> *const c_char {
    VERSION_CSTR.as_ptr() as *const c_char
}

/// Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`.
///
/// # Safety
///
/// - `out_result` must be a valid, writable pointer to a [`CctagResult`].
/// - `data` must be non-null and readable for `(height - 1) * stride + width` bytes.
/// - Call [`cctag_result_free`] on `out_result` when done.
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
/// # Safety
///
/// - `out_result` must be a valid, writable pointer to a [`CctagResult`].
/// - `data` must be non-null and readable for `width * height * 3` bytes.
/// - Call [`cctag_result_free`] on `out_result` when done.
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
/// # Safety
///
/// - `out_result` must be a valid, writable pointer to a [`CctagResult`].
/// - `data` must be non-null and readable for `width * height * 3` bytes.
/// - Call [`cctag_result_free`] on `out_result` when done.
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

/// Releases all heap memory owned by `result` and resets its fields to null/zero.
///
/// Passing `NULL` or calling this function multiple times on the same
/// [`CctagResult`] is a safe no-op.
///
/// # Safety
///
/// If non-null, `result` must point to a [`CctagResult`] initialized by one of
/// the `cctag_detect_*` functions or zero-initialized.
#[no_mangle]
pub unsafe extern "C" fn cctag_result_free(result: *mut CctagResult) {
    if result.is_null() {
        return;
    }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    use cctag_core::render_marker_gray;

    #[test]
    fn version_returns_valid_cstr() {
        let ptr = cctag_version();
        assert!(!ptr.is_null());
        let ver = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap();
        assert_eq!(ver, env!("CARGO_PKG_VERSION"));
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
            assert_eq!(rgb_m.cx, bgr_m.cx);
            assert_eq!(rgb_m.cy, bgr_m.cy);
            cctag_result_free(&mut rgb_res);
            cctag_result_free(&mut bgr_res);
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
            cctag_result_free(ptr::null_mut());

            // Null data pointer
            let mut res = CctagResult::default();
            assert_eq!(
                cctag_detect_gray(ptr::null(), 16, 16, 16, 3, &mut res),
                CctagStatus::CCTAG_ERR_NULL_POINTER
            );
            assert!(!res.error_message.is_null());
            cctag_result_free(&mut res);
            assert!(res.error_message.is_null());

            // Invalid crown count
            let dummy = vec![255u8; 32 * 32];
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
