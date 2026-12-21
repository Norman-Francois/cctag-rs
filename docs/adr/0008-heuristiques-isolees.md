# ADR-0008 — Legacy heuristics isolated and named

- **Status**: Accepted
- **Date**: 2026-12-17

> **Update (2026-12-20)** — the names `Params::ELLIPSE_QUALITY_STEPS` do not exist. The heuristics are exposed via `Params::rejects_for_insufficient_outer_points` and `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR` (`params.rs`). The rejection heuristic is **applied** in `detect/assemble.rs` (ADR-0025).

## Context

The C++ pipeline contains many heuristics explicitly marked `TODO` by
the authors themselves (`// todo@Lilian: remove this heuristic`, `// TODO@stian: remove
allocation from loop iteration`). Examples:

- ellipse quality compared against steps `0.35 / 0.45 / 0.5 / 0.96` crossed with
  pixel counts `50 / 70 / 100 / 200 / 300`;
- search radius `2.5 × flowLength` and length filter `0.666–1.5`;
- semi-axis ratio bounded to `[0.05, 20]` then `[0.125, 8]` depending on the stage.

These values are part of the observed behavior: removing them would break
compatibility. Copying them as scattered literals would make the code unmaintainable.

## Decision

- All these constants are grouped in `Params` or in named associated constants
  (`Params::ELLIPSE_QUALITY_STEPS`, `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR`, …) with a
  comment stating that they are kept for compatibility.
- Heuristics that are not needed for the final result are **not**
  reproduced (for example the copies of `outerEllipsePoints` in loops, or the
  debug blocks guarded by `CCTAG_SERIALIZE`).
- Each retained heuristic has a test documenting its effect (fixture or
  test comment).

## Consequences

- Positive: compatibility preserved without scattered "archaeological code".
- Positive: a group of heuristics could be disabled in a future version
  via an explicit parameter.
- Negative: a certain number of constants remains visible in `params.rs`.

## Rejected alternatives

- **Outright removal**: would break detection on the reference images.
- **Literal copy**: technical debt and thresholds that are impossible to audit.
