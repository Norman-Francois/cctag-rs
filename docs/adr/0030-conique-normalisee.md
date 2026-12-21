# ADR-0030 — Full conic normalization in `Ellipse::from_conic`

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

`Ellipse::from_conic` computed the semi-axes solely from the eigenvalues of the 2×2 quadratic submatrix `(c11, c12, c22)`, without normalizing by the centered constant term `wCentre` (`c13*cx + c23*cy + c33`). As soon as the conic matrix carried an arbitrary scale factor or a negative sign — notably during the `M^T C_plan M` back-projection of concentric ellipses and in the LMeDs — the semi-axes were wrong by a factor of `~100×`.

## Decision

Port `Ellipse::computeParameters` from `alicevision/CCTag` exactly (`Ellipse.cpp:103-156`):
- compute `thetarad = 0.5 * atan2(2*c12, c11 - c22)`, `tuCentre`, `tvCentre` and `wCentre = Ao - Auu*tu^2 - Avv*tv^2`;
- derive `Ru = -wCentre / Auu` and `Rv = -wCentre / Avv`, then `a = sqrt(Ru)`, `b = sqrt(Rv)`;
- keep the invariants `a >= b` and `angle ∈ (-π/2, π/2]` via `Ellipse::new` (ADR-0007).

## Consequences

- Positive: full invariance to the conic's scale factor and sign; the 6 ellipses of the detected markers recover their exact dimensions in pixels.
- Negative: none; the computation remains closed-form, a few `f32` operations.
