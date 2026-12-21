/*
 * C ABI for cctag-rs (MPL-2.0).
 * Generated via cbindgen from crates/cctag-c/src/lib.rs.
 * Regenerate with:
 *   cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output crates/cctag-c/include/cctag.h crates/cctag-c
 */

#ifndef CCTAG_H
#define CCTAG_H

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

/**
 * Built-in preset: balanced default configuration for general-purpose detection.
 */
#define CCTAG_PRESET_DEFAULT 0

/**
 * Built-in preset: extra pyramid layers for large markers occupying a wide fraction of the image.
 */
#define CCTAG_PRESET_LARGE_MARKERS 1

/**
 * Built-in preset: lower Canny and voting thresholds for low-contrast or dimly lit images.
 */
#define CCTAG_PRESET_LOW_CONTRAST 2

/**
 * Built-in preset: geometric localization only (skips crown-ratio identification).
 */
#define CCTAG_PRESET_LOCALIZE_ONLY 3

/**
 * Status code returned by `cctag_*` FFI functions.
 */
enum CctagStatus
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : int32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * Operation completed successfully.
   */
  CCTAG_OK = 0,
  /**
   * A required pointer argument was `NULL`.
   */
  CCTAG_ERR_NULL_POINTER = 1,
  /**
   * Invalid image dimensions, stride, or buffer size.
   */
  CCTAG_ERR_INVALID_IMAGE = 2,
  /**
   * Marker bank error.
   */
  CCTAG_ERR_BANK = 3,
  /**
   * Ellipse fitting error.
   */
  CCTAG_ERR_ELLIPSE_FITTING = 4,
  /**
   * Marker identification error.
   */
  CCTAG_ERR_IDENTIFICATION = 5,
  /**
   * I/O error.
   */
  CCTAG_ERR_IO = 6,
  /**
   * Invalid detection configuration (e.g. unsupported `n_crowns`).
   */
  CCTAG_ERR_CONFIG = 7,
  /**
   * A Rust panic was caught at the FFI boundary.
   */
  CCTAG_ERR_PANIC = 8,
  /**
   * Internal or unrecognized error variant.
   */
  CCTAG_ERR_INTERNAL = 9,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum CctagStatus CctagStatus;
#else
typedef int32_t CctagStatus;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * Classification status of a detected marker candidate.
 */
enum CctagDetectionStatus
#if defined(__cplusplus) || __STDC_VERSION__ >= 202311L
  : int32_t
#endif // defined(__cplusplus) || __STDC_VERSION__ >= 202311L
 {
  /**
   * Reliably identified marker.
   */
  CCTAG_STATUS_RELIABLE = 0,
  /**
   * Geometrically localized, but identification did not succeed.
   */
  CCTAG_STATUS_UNIDENTIFIED = 1,
  /**
   * No radial cuts could be selected during identification.
   */
  CCTAG_STATUS_NO_SELECTED_CUTS = 2,
  /**
   * Rejected by geometric validation checks.
   */
  CCTAG_STATUS_REJECTED = 3,
  /**
   * Unrecognized future status variant.
   */
  CCTAG_STATUS_UNKNOWN = 4,
};
#ifndef __cplusplus
#if __STDC_VERSION__ >= 202311L
typedef enum CctagDetectionStatus CctagDetectionStatus;
#else
typedef int32_t CctagDetectionStatus;
#endif // __STDC_VERSION__ >= 202311L
#endif // __cplusplus

/**
 * Opaque reusable detector handle holding validated parameters and a preloaded marker bank.
 *
 * Create with `cctag_detector_new()` and release with `cctag_detector_free()`.
 * Concurrent read-only calls to `cctag_detector_detect_*()` on the same detector
 * are thread-safe.
 */
typedef struct CctagDetector CctagDetector;

/**
 * Tunable detection parameters passed to `cctag_detector_new()`.
 *
 * Initialize with `cctag_params_default()` or `cctag_params_preset()` before
 * adjusting individual fields so forward-compatible defaults are preserved.
 */
typedef struct CctagParams {
  /**
   * Number of concentric crowns (3 or 4).
   */
  size_t n_crowns;
  /**
   * Worker thread count (0 = automatic / all CPU cores, >= 1 = fixed).
   */
  size_t num_threads;
  /**
   * Total number of pyramid layers to build.
   */
  size_t number_of_multires_layers;
  /**
   * Number of pyramid layers to process for detection.
   */
  size_t number_of_processed_multires_layers;
  /**
   * Lower hysteresis threshold for Canny edge detection.
   */
  float canny_thr_low;
  /**
   * Upper hysteresis threshold for Canny edge detection.
   */
  float canny_thr_high;
  /**
   * Minimum gradient magnitude required to cast a vote.
   */
  int32_t thr_gradient_mag_in_vote;
  /**
   * Whether to run crown-ratio identification (false = localize only).
   */
  bool do_identification;
} CctagParams;

/**
 * Canonical ellipse parameters (`a >= b > 0`, `angle` in `(-pi/2, pi/2]`).
 */
typedef struct CctagEllipse {
  /**
   * Ellipse center X coordinate (pixels).
   */
  float cx;
  /**
   * Ellipse center Y coordinate (pixels).
   */
  float cy;
  /**
   * Semi-major axis length (pixels).
   */
  float a;
  /**
   * Semi-minor axis length (pixels).
   */
  float b;
  /**
   * Orientation angle of the semi-major axis (radians).
   */
  float angle;
} CctagEllipse;

/**
 * Flat C representation of a detected CCTag marker.
 */
typedef struct CctagMarker {
  /**
   * `true` if `id` is valid; `false` if the marker could not be identified.
   */
  bool has_id;
  /**
   * 0-based marker bank ID when `has_id` is `true` (0 otherwise).
   */
  size_t id;
  /**
   * Estimated subpixel image center X coordinate (pixels).
   */
  float cx;
  /**
   * Estimated subpixel image center Y coordinate (pixels).
   */
  float cy;
  /**
   * Detection quality score.
   */
  float quality;
  /**
   * Pyramid layer index where the marker was detected.
   */
  size_t pyramid_level;
  /**
   * Scale factor between `pyramid_level` and the input image.
   */
  float scale;
  /**
   * Classification status of the candidate.
   */
  CctagDetectionStatus status;
  /**
   * `true` if `outer_ellipse` is populated; `false` if unavailable.
   */
  bool has_outer_ellipse;
  /**
   * Outermost ellipse (zero-initialized when `has_outer_ellipse` is `false`).
   */
  struct CctagEllipse outer_ellipse;
  /**
   * Image-to-marker-plane homography in row-major order.
   */
  float homography[9];
} CctagMarker;

/**
 * Result buffer populated by `cctag_detect_*()` and `cctag_detector_detect_*()`.
 *
 * Always release with `cctag_result_free()` once finished, even if a call
 * returned an error status (in case `error_message` was allocated).
 *
 * @warning Passing an already-populated `CctagResult` to a detection function
 * without calling `cctag_result_free()` first overwrites its fields and leaks
 * any previously allocated `markers` / `error_message` buffers.
 */
typedef struct CctagResult {
  /**
   * Heap-allocated array of `len` markers (`NULL` when empty or on error).
   */
  struct CctagMarker *markers;
  /**
   * Number of valid elements in `markers`.
   */
  size_t len;
  /**
   * Optional NUL-terminated UTF-8 error message (`NULL` on success).
   */
  char *error_message;
} CctagResult;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

/**
 * Returns a static NUL-terminated UTF-8 string containing the `cctag-c` version.
 *
 * The returned pointer is valid for the entire lifetime of the process and
 * must NOT be freed by the caller.
 */
const char *cctag_version(void);

/**
 * Returns the default detection parameters for `n_crowns` (3 or 4).
 */
struct CctagParams cctag_params_default(size_t n_crowns);

/**
 * Returns detection parameters initialized from a built-in `CCTAG_PRESET_*` constant
 * for `n_crowns` (3 or 4).
 *
 * Unrecognized `preset` values safely fall back to `CCTAG_PRESET_DEFAULT`.
 */
struct CctagParams cctag_params_preset(int32_t preset, size_t n_crowns);

/**
 * Creates a reusable `CctagDetector` holding validated `params` and a preloaded marker bank.
 *
 * Release the returned handle with `cctag_detector_free()`.
 *
 * @param params       Non-null pointer to an initialized `CctagParams`.
 * @param out_detector Non-null `CctagDetector **` set to the created handle on success,
 *                     or `NULL` on error.
 *
 * # Safety
 *
 * - `params` must be a valid, readable pointer to a `CctagParams`.
 * - `out_detector` must be a valid, writable `CctagDetector **`.
 */
CctagStatus cctag_detector_new(const struct CctagParams *params,
                               struct CctagDetector **out_detector);

/**
 * Releases a `CctagDetector` created by `cctag_detector_new()`.
 *
 * Passing `NULL` is a safe no-op.
 *
 * # Safety
 *
 * If non-null, `detector` must have been returned by `cctag_detector_new()` and
 * must not be freed more than once.
 */
void cctag_detector_free(struct CctagDetector *detector);

/**
 * Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`
 * using a reusable `CctagDetector`.
 *
 * @param detector   Non-null handle returned by `cctag_detector_new()`.
 * @param data       Non-null pointer readable for `(height - 1) * stride + width` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width`).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detector_detect_gray(const struct CctagDetector *detector,
                                       const uint8_t *data,
                                       uint32_t width,
                                       uint32_t height,
                                       size_t stride,
                                       struct CctagResult *out_result);

/**
 * Detects CCTag markers in a strided RGB24 buffer (`stride` in bytes per row,
 * `>= width * 3`) using a reusable `CctagDetector`.
 *
 * @param detector   Non-null handle returned by `cctag_detector_new()`.
 * @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width * 3`).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detector_detect_rgb(const struct CctagDetector *detector,
                                      const uint8_t *data,
                                      uint32_t width,
                                      uint32_t height,
                                      size_t stride,
                                      struct CctagResult *out_result);

/**
 * Detects CCTag markers in a strided BGR24 buffer (OpenCV order, `stride` in bytes
 * per row, `>= width * 3`) using a reusable `CctagDetector`.
 *
 * @param detector   Non-null handle returned by `cctag_detector_new()`.
 * @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width * 3`).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detector_detect_bgr(const struct CctagDetector *detector,
                                      const uint8_t *data,
                                      uint32_t width,
                                      uint32_t height,
                                      size_t stride,
                                      struct CctagResult *out_result);

/**
 * Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`.
 *
 * @param data       Non-null pointer readable for `(height - 1) * stride + width` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width`).
 * @param n_crowns   Number of concentric crowns (3 or 4).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detect_gray(const uint8_t *data,
                              uint32_t width,
                              uint32_t height,
                              size_t stride,
                              size_t n_crowns,
                              struct CctagResult *out_result);

/**
 * Detects CCTag markers in a packed RGB24 buffer (`width * height * 3` bytes).
 *
 * @param data       Non-null pointer readable for `width * height * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param n_crowns   Number of concentric crowns (3 or 4).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detect_rgb(const uint8_t *data,
                             uint32_t width,
                             uint32_t height,
                             size_t n_crowns,
                             struct CctagResult *out_result);

/**
 * Detects CCTag markers in a packed BGR24 buffer (`width * height * 3` bytes, OpenCV order).
 *
 * @param data       Non-null pointer readable for `width * height * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param n_crowns   Number of concentric crowns (3 or 4).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detect_bgr(const uint8_t *data,
                             uint32_t width,
                             uint32_t height,
                             size_t n_crowns,
                             struct CctagResult *out_result);

/**
 * Detects CCTag markers in a strided RGB24 buffer (`stride` in bytes per row, `>= width * 3`).
 *
 * @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width * 3`).
 * @param n_crowns   Number of concentric crowns (3 or 4).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detect_rgb_strided(const uint8_t *data,
                                     uint32_t width,
                                     uint32_t height,
                                     size_t stride,
                                     size_t n_crowns,
                                     struct CctagResult *out_result);

/**
 * Detects CCTag markers in a strided BGR24 buffer (OpenCV order, `stride` in bytes
 * per row, `>= width * 3`).
 *
 * @param data       Non-null pointer readable for `(height - 1) * stride + width * 3` bytes.
 * @param width      Image width in pixels (1..=32768).
 * @param height     Image height in pixels (1..=32768).
 * @param stride     Row pitch in bytes (`>= width * 3`).
 * @param n_crowns   Number of concentric crowns (3 or 4).
 * @param out_result Non-null pointer to a `CctagResult` (free with `cctag_result_free()`).
 *
 * # Safety
 *
 * Caller must ensure pointer validity and buffer bounds match the documented contract.
 */
CctagStatus cctag_detect_bgr_strided(const uint8_t *data,
                                     uint32_t width,
                                     uint32_t height,
                                     size_t stride,
                                     size_t n_crowns,
                                     struct CctagResult *out_result);

/**
 * Releases all heap memory owned by `result` and resets its fields to null/zero.
 *
 * Passing `NULL` or calling this function multiple times on the same
 * `CctagResult` is a safe no-op.
 *
 * # Safety
 *
 * If non-null, `result` must point to a `CctagResult` initialized by one of
 * the `cctag_detect_*()` / `cctag_detector_detect_*()` functions or zero-initialized.
 */
void cctag_result_free(struct CctagResult *result);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* CCTAG_H */
