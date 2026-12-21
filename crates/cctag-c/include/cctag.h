/*
 * C ABI for cctag-rs (MPL-2.0).
 * Generated via cbindgen from crates/cctag-c/src/lib.rs.
 * Regenerate with:
 *   cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output crates/cctag-c/include/cctag.h
 */

#ifndef CCTAG_H
#define CCTAG_H

#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>

/**
 * Status code returned by `cctag_*` FFI functions.
 */
typedef enum CctagStatus {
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
} CctagStatus;

/**
 * Classification status of a detected marker candidate.
 */
typedef enum CctagDetectionStatus {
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
} CctagDetectionStatus;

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
   * 0-based marker bank ID when `has_id` is `true` (`0` otherwise).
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
  enum CctagDetectionStatus status;
  /**
   * Outermost ellipse (zero-initialized if unavailable).
   */
  struct CctagEllipse outer_ellipse;
  /**
   * Image-to-marker-plane homography in row-major order.
   */
  float homography[9];
} CctagMarker;

/**
 * Result buffer populated by `cctag_detect_*`.
 *
 * Always release with [`cctag_result_free`] once finished, even if a call
 * returned an error status (in case `error_message` was allocated).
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
 * must **not** be freed by the caller.
 */
const char *cctag_version(void);

/**
 * Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`.
 *
 * # Safety
 *
 * - `out_result` must be a valid, writable pointer to a [`CctagResult`].
 * - `data` must be non-null and readable for `(height - 1) * stride + width` bytes.
 * - Call [`cctag_result_free`] on `out_result` when done.
 */
enum CctagStatus cctag_detect_gray(const uint8_t *data,
                                   uint32_t width,
                                   uint32_t height,
                                   size_t stride,
                                   size_t n_crowns,
                                   struct CctagResult *out_result);

/**
 * Detects CCTag markers in a packed RGB24 buffer (`width * height * 3` bytes).
 *
 * # Safety
 *
 * - `out_result` must be a valid, writable pointer to a [`CctagResult`].
 * - `data` must be non-null and readable for `width * height * 3` bytes.
 * - Call [`cctag_result_free`] on `out_result` when done.
 */
enum CctagStatus cctag_detect_rgb(const uint8_t *data,
                                  uint32_t width,
                                  uint32_t height,
                                  size_t n_crowns,
                                  struct CctagResult *out_result);

/**
 * Detects CCTag markers in a packed BGR24 buffer (`width * height * 3` bytes, OpenCV order).
 *
 * # Safety
 *
 * - `out_result` must be a valid, writable pointer to a [`CctagResult`].
 * - `data` must be non-null and readable for `width * height * 3` bytes.
 * - Call [`cctag_result_free`] on `out_result` when done.
 */
enum CctagStatus cctag_detect_bgr(const uint8_t *data,
                                  uint32_t width,
                                  uint32_t height,
                                  size_t n_crowns,
                                  struct CctagResult *out_result);

/**
 * Releases all heap memory owned by `result` and resets its fields to null/zero.
 *
 * Passing `NULL` or calling this function multiple times on the same
 * [`CctagResult`] is a safe no-op.
 *
 * # Safety
 *
 * If non-null, `result` must point to a [`CctagResult`] initialized by one of
 * the `cctag_detect_*` functions or zero-initialized.
 */
void cctag_result_free(struct CctagResult *result);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* CCTAG_H */
