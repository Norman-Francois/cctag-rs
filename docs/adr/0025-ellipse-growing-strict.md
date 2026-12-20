# ADR-0025 — Strict ellipse growing

- **Status**: Accepted — supersedes the fallback of ADR-0018
- **Date**: 2026-12-18

## Context

ADR-0018 tolerated partial arcs and used growth by global sweep. This kept
candidates that would never have passed CCTag's checks.

## Decision

- Port `isGoodEGPoints`/`innerProdMin`, `computeHull`, `isInHull` (sign of the
  inner/outer conics) and `connectedPoint` (depth-first traversal inside the
  hull with a per-run processing mask).
- Reproduce the two phases of `ellipseGrowing2`:
  1. if the initialization is not good, grow a circle and keep the best point
     set over 6 iterations;
  2. fit the ellipse on the retained set, then grow until stabilization.
- Restore the `points / perimeter` quality and the `realSize` heuristic from
  `Params`.

## Consequences

- Positive: behavior consistent with `Detection.cpp`/`EllipseGrowing.cpp`.
- Negative: fewer candidates survive; this is expected.
