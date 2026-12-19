/*
 * C ABI for cctag-rs (MPL-2.0).
 * Generated via cbindgen from crates/cctag-c/src/lib.rs.
 * Regenerate with:
 *   cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output crates/cctag-c/include/cctag.h
 */

#ifndef CCTAG_H
#define CCTAG_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/**
 * Status code returned by `cctag_*` FFI functions.
 */
typedef enum CctagStatus {
    /** Operation completed successfully. */
    CCTAG_OK = 0,
    /** A required pointer argument was `NULL`. */
    CCTAG_ERR_NULL_POINTER = 1,
    /** Invalid image dimensions, stride, or buffer size. */
    CCTAG_ERR_INVALID_IMAGE = 2,
    /** Marker bank error. */
    CCTAG_ERR_BANK = 3,
    /** Ellipse fitting error. */
    CCTAG_ERR_ELLIPSE_FITTING = 4,
    /** Marker identification error. */
    CCTAG_ERR_IDENTIFICATION = 5,
    /** I/O error. */
    CCTAG_ERR_IO = 6,
    /** Invalid detection configuration (e.g. unsupported `n_crowns`). */
    CCTAG_ERR_CONFIG = 7,
    /** A Rust panic was caught at the FFI boundary. */
    CCTAG_ERR_PANIC = 8,
    /** Internal or unrecognized error variant. */
    CCTAG_ERR_INTERNAL = 9,
} CctagStatus;

/**
 * Classification status of a detected marker candidate.
 */
typedef enum CctagDetectionStatus {
    /** Reliably identified marker. */
    CCTAG_STATUS_RELIABLE = 0,
    /** Geometrically localized, but identification did not succeed. */
    CCTAG_STATUS_UNIDENTIFIED = 1,
    /** No radial cuts could be selected during identification. */
    CCTAG_STATUS_NO_SELECTED_CUTS = 2,
    /** Rejected by geometric validation checks. */
    CCTAG_STATUS_REJECTED = 3,
    /** Unrecognized future status variant. */
    CCTAG_STATUS_UNKNOWN = 4,
} CctagDetectionStatus;

/**
 * Canonical ellipse parameters (`a >= b > 0`, `angle` in `(-pi/2, pi/2]`).
 */
typedef struct CctagEllipse {
    float cx;
    float cy;
    float a;
    float b;
    float angle;
} CctagEllipse;

/**
 * Flat C representation of a detected CCTag marker.
 */
typedef struct CctagMarker {
    bool has_id;
    size_t id;
    float cx;
    float cy;
    float quality;
    size_t pyramid_level;
    float scale;
    CctagDetectionStatus status;
    CctagEllipse outer_ellipse;
    float homography[9];
} CctagMarker;

/**
 * Result buffer populated by `cctag_detect_*`.
 *
 * Always release with `cctag_result_free()` once finished, even if a call
 * returned an error status (in case `error_message` was allocated).
 */
typedef struct CctagResult {
    CctagMarker *markers;
    size_t len;
    char *error_message;
} CctagResult;

#ifdef __cplusplus
extern "C" {
#endif /* __cplusplus */

/**
 * Returns a static NUL-terminated UTF-8 string containing the `cctag-c` version.
 * The returned pointer must NOT be freed by the caller.
 */
const char *cctag_version(void);

/**
 * Detects CCTag markers in an 8-bit grayscale buffer with explicit row `stride`.
 */
CctagStatus cctag_detect_gray(
    const uint8_t *data,
    uint32_t width,
    uint32_t height,
    size_t stride,
    size_t n_crowns,
    CctagResult *out_result
);

/**
 * Detects CCTag markers in a packed RGB24 buffer (`width * height * 3` bytes).
 */
CctagStatus cctag_detect_rgb(
    const uint8_t *data,
    uint32_t width,
    uint32_t height,
    size_t n_crowns,
    CctagResult *out_result
);

/**
 * Detects CCTag markers in a packed BGR24 buffer (`width * height * 3` bytes, OpenCV order).
 */
CctagStatus cctag_detect_bgr(
    const uint8_t *data,
    uint32_t width,
    uint32_t height,
    size_t n_crowns,
    CctagResult *out_result
);

/**
 * Releases all heap memory owned by `result` and resets its fields to null/zero.
 * Passing `NULL` or calling this function multiple times is safe.
 */
void cctag_result_free(CctagResult *result);

#ifdef __cplusplus
} /* extern "C" */
#endif /* __cplusplus */

#endif /* CCTAG_H */
