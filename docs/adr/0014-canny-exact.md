# ADR-0014 — Exact Canny (supersedes ADR-0006)

- **Status**: Accepted — supersedes ADR-0006
- **Date**: 2026-12-17

> **Update (2026-12-20)** — point 5 is in effect: `imageproc` is no longer a dependency (neither normal nor dev) of the workspace.
>
> **Update (2026-12-22)** — `filter_9x9` has been replaced by a strip-based rank-1 separable 9x9 `f32` implementation (`gradients_separable_9x9` using `KERNEL_G_1D` and `KERNEL_D_1D`), preserving bit-for-bit determinism between sequential and parallel execution while keeping peak memory bounded.

## Context

ADR-0006 recomposed Canny from `imageproc` primitives (3x3 Sobel, Gaussian
smoothing, normalized thresholds). Comparisons with the C++ tool show that this
approximation alters edge points and the gradient field right at the start of
the pipeline, propagating into false positives and wrong IDs.

The reference code `filter/cvRecode.cpp` uses:

- a **9x9** Gaussian derivative kernel (constant, hardcoded);
- integer gradients `CV_16SC1`;
- a **rounded L2** magnitude (`CV_CANNY_L2_GRADIENT`);
- thresholds `floor(cannyThr * 256)` (so 2 and 10 by default);
- OpenCV NMS with comparisons against neighboring magnitude rows;
- OpenCV 8-neighbor hysteresis;
- then **thinning** via two 512-entry LUTs (`filter/thinning.cpp`).

`Level::setLevel` uses `cv::resize` with **INTER_LINEAR** (triangle)
interpolation, not a Gaussian filter.

## Decision

1. Port the 9x9 kernel constants and thinning LUTs into `image/canny_tables.rs`,
   generated from the C++ sources to avoid transcription errors.
2. Recompute gradients in f32 then saturate them to i16 with `round_ties_even`
   (equivalent to `cvRound`/`saturate_cast<short>`).
3. Reproduce OpenCV NMS and hysteresis exactly, then thinning.
4. Replace Gaussian pyramid downsampling with bilinear (triangle)
   interpolation, matching `cv::resize`.
5. Remove `imageproc` from core dependencies; it remains available for tests
   and benchmarks only.

## Consequences

- Positive: edges and gradients are comparable pixel-for-pixel with the oracle;
  this is a prerequisite for aiming at 99.9% agreement.
- Positive: no native dependency added.
- Negative: non-separable 9x9 convolution in naive Rust: higher CPU cost than
  3x3 Sobel. A separable optimization will be evaluated in `benches/`.

## Rejected alternatives

- **Keeping `imageproc` and calibrating thresholds**: fidelity ceiling is too
  low (the gradients themselves are different).
- **Calling OpenCV via FFI**: violates ADR-0002.
