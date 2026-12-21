# ADR-0017 — Deterministic LMeDs for outlier removal

- **Status**: Accepted
- **Date**: 2026-12-17

> **Update (2026-12-20)** — `SmallRng`/`rand` and seed `1` were replaced by a local `Pcg32` with seed `271828` (ADR-0031). `Params::seed` defaults to `271828` and `rand` is no longer a dependency.

## Context

CCTag's `outlierRemoval` uses LMeDs: 70 random draws of 5 points, conic
fitting, median of polar distances, then filtering points whose weighted
distance is below `threshold * Sm`. Our old iterative median-distance filter
produced outer ellipses too far from the actual rings.

## Decision

- Port the LMeDs algorithm: regular subsampling (60 points), 70 iterations,
  exact 5x5 matrix, constrained conic `Q33 = 1`, polar distance
  `conic(p)^2 / |grad|`, weight `255 / |gradient|`.
- Use a local `SmallRng` seeded by `Params::seed` (default 1) instead of the
  global C++ RNG (`srand(1)`): guaranteed reproducibility (ADR-0005).
- Add `rand` as a core dependency.

## Consequences

- Positive: robust outer ellipse, compatible with CCTag thresholds.
- Positive: deterministic even with multiple detections in the same process.
- Negative: additional CPU cost (70 5x5 solves per candidate), to be measured
  in `benches/`.
