# Known Limitations

This page documents the current operational limits and intentional scope boundaries of **`cctag-rs`**.

## Image Dimensions

- **Maximum dimension:** `32,768 × 32,768` pixels (`cctag_core::MAX_IMAGE_DIMENSION`). Images exceeding this limit return `CctagError::InvalidImage` immediately without allocating buffers, preventing signed 32-bit index overflows in padded Canny buffers.
- **Minimum dimension:** `3 × 3` pixels for Canny edge detection. Empty (`0 × 0`) images return `CctagError::InvalidImage`.

## Marker Size & Geometry

- **Minimum marker diameter:** Very small markers (outer diameter below ~18–20 px in the finest processed pyramid level) rarely have enough edge points to survive S2–S5 voting and ellipse fitting. Increase image resolution or move the camera closer for reliable detection.
- **Extreme perspective:** Supported up to an outer ellipse aspect ratio of approximately `a/b ≤ 8.0`. Beyond that (`≥ 80°` tilt), inner crowns narrow to `~1–2 px` and vote/flow thresholds become sensitive to single edge points.
- **Heavy border clipping (`> 50%` out of frame):** Unlike upstream C++ (`thinning.cpp`), `canny::thin` clears the `1 px` image border (`ADR-0039`), and markers cropped past half their perimeter typically fail S5 coverage checks or suffer large center errors even if recovered.
- **Lens distortion:** `cctag-rs` detects markers directly in image coordinates without lens undistortion. Strong radial distortion (e.g., fisheye lenses) can bend circular crowns into non-elliptical shapes and lower Orazio cut agreement; undistort images before detection or apply lens correction downstream.
- **Ellipse center vs. projected circle center:** Under strong perspective, the geometric center of a projected ellipse does not strictly coincide with the projection of the 3D circle center. `cctag-rs` refines the center photometrically using the marker's homography (S7), matching `alicevision/CCTag`.

## Lighting & Contrast

- **Severe specular glare or saturated highlights:** Overexposed pixels flatten gradient magnitudes and break crown edge continuity. Use matte target paper and diffuse lighting.
- **Low contrast:** If markers are missed in dim or hazy scenes, try `--preset low-contrast` or inspect edge maps via `--debug-dir`.
- **16-bit images:** Input images are converted to 8-bit grayscale internally. For 16-bit TIFF/PNG captures, enable `--normalize-16bit` in the CLI to stretch the dynamic range before detection.

## Scope Boundaries

- **CPU-only:** No GPU/CUDA backend is provided in v0.1. Multi-core performance uses Rayon with deterministic output.
- **No built-in 3D pose estimation:** `cctag-rs` outputs 2D marker centers, concentric ellipses, and homographies. Camera pose (`rvec`/`tvec`) should be computed downstream with your camera intrinsics.
- **Dictionary size:** Like `alicevision/CCTag`, 3-crown markers provide **32 IDs** (`0..=31`) and 4-crown markers provide **128 IDs** (`0..=127`).
