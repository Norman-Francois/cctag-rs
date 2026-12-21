# ADR-0031 — Direct Fitzgibbon fit and local `Pcg32` PRNG

- **Status**: Accepted — complements ADR-0013 and ADR-0017
- **Date**: 2026-12-18

## Context

1. Ellipse fitting used an algebraic 6-column SVD without the `4ac - b² > 0` constraint, diverging on partial arcs and during ellipse growing.
2. The LMeDs and `isAnotherSegment` used `SmallRng` (the `rand` crate) with `seed = 1`, whereas `alicevision/CCTag` uses `pcg32` (`Statistic.cpp:18`, seed `271828`) with the median `medianRef(v) = v[v.len() / 2]`.

## Decision

- Port the direct Fitzgibbon / Halir-Flusser fit (`Fitting.cpp:43-204`: matrices `S1, S2, S3`, `M = C1⁻¹ (S1 + S2 T)`, real 3×3 eigenvectors with `4 a₀ a₂ - a₁² > 0`, then `to_ellipse` via a symmetric 2×2 SVD).
- Implement `Pcg32` (`setseq_xsh_rr_64_32`) in pure Rust with no external dependency (`rand` removed from `cctag-core`) and no mutable global state (ADR-0005), instantiated per detection from `Params::seed` (default `271828`).
- Align `robust_outlier_removal` and `is_another_segment` with `medianRef` and the C++ floating-point subsampling.

## Consequences

- Positive: removal of an external dependency (`rand`), exact parity of LMeDs draws and ellipse geometry on partial arcs.
- Negative: the 3×3 eigen solver is maintained in `detect/fitting.rs`.
