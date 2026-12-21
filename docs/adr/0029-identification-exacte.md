# ADR-0029 — Exact identification (supersedes the approximation of ADR-0023)

- **Status**: Accepted — supersedes ADR-0023
- **Date**: 2026-12-18

## Context

ADR-0023 normalized the Orazio distance by the number of samples to avoid an
`exp` underflow. This changed the scale of the probabilities and therefore the
`minIdentProba` threshold. The cut chain was also approximate (16 cuts, no
variance, no sub-pixel refinement).

## Decision

- Port exactly:
  - `getSortedOuterPoints` (angular sort, 150 points);
  - `collectCuts` / `cutInterpolated` (100 samples, `beginSig = 0.25/0.26`);
  - `selectCutCheapUniform` (variance > 50% of the max variance, 22 cuts);
  - `outerEdgeRefinement` (3 Gaussian kernels σ = 0.5/1/1.5, 20 samples);
  - `getCanonicForm` from the conic, canonical homography, ellipse-conditioned
    grid, `costFunctionGlob`;
  - `orazioDistanceRobust` with non-normalized `exp(-distance)`, computed in
    log-sum-exp to preserve ordering and avoid underflow;
  - decision: most-voted ID, score = mean of the winning probabilities,
    reliable if `score > minIdentProba` (1e-6);
  - ellipses = images of the `1/ratio` circles by the inverse homography.
- The `_useLMDif` parameter remains without effect, as in the C++ (ADR-0022).

## Consequences

- Positive: identification follows the reference code, not a heuristic.
- Negative: more computation per marker; golden calibration is still needed to
  validate the numerical constants.
