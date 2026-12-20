# ADR-0003 — Exact bank compatibility and f32 computation

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

CCTag markers have already been printed. The port must recognize them with the same
IDs. The original's bank is not generated at runtime: it is hard-coded
in `CCTagMarkersBank.cpp` (`idThreeCrowns[32][5]`, `idFourCrowns[128][7]`), with
Euclidean-distance matching and rejection if `norm > 0.6f`. The original computes in
`float` (Eigen::Vector3f).

## Decision

- Embed the ratio tables **as they are** (f32 literals) in `bank.rs`.
- Reproduce `identify()`: sum of squared differences, square root, threshold
  `0.6f`, `ID = index + 1`.
- Use `f32` as the public and internal scalar type, with an alias `Scalar = f32`.

## Consequences

- Positive: binary compatibility with existing markers and published thresholds.
- Positive: SIMD performance and reduced memory.
- Negative: ellipse-fitting precision remains limited; regression tests
  must use explicit tolerances.
- Negative: a later switch to f64 would require recalibrating the thresholds.

## Rejected alternatives

- **f64 everywhere**: better numerical stability but breaks compatibility with
  the expected thresholds and results.
- **Generic f32/f64 from v1**: complicates the public API and the future bindings.
