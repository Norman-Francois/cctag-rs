# ADR-0006 — Canny recomposed from `imageproc` primitives

- **Status**: Superseded by [ADR-0014](0014-canny-exact.md)
- **Date**: 2026-12-17

## Context

CCTag uses an OpenCV-derived Canny with normalized thresholds
(`cannyThrLow = 0.01`, `cannyThrHigh = 0.04`) and then works directly on the
`dx`/`dy` gradients for voting. `imageproc` provides a ready-made `canny` but
with different threshold semantics and non-maximum suppression.

## Decision

Do not blindly call `imageproc::canny`. Compose stage S2 from
`imageproc` primitives (`filter::gaussian_blur`, `gradients::sobel_gradients`,
`contrast` / morphology) with:

1. controlled Gaussian smoothing;
2. Sobel gradient → magnitude and orientation;
3. explicit directional non-maximum suppression;
4. hysteresis with the two thresholds from `Params`, converted to gradient values.

The thresholds are **calibrated against the oracle** (ADR-0012) and stored in `Params`, never
hard-coded.

## Consequences

- Positive: behavior is tunable and testable stage by stage.
- Positive: no OpenCV dependency (ADR-0002).
- Negative: Canny code to maintain (~150 lines), isolated in `image/canny.rs`.

## Rejected alternatives

- **Direct `imageproc::canny`**: incompatible thresholds and gradients not exposed as
  needed for voting.
- **Copying OpenCV's Canny**: native dependency and different license.
