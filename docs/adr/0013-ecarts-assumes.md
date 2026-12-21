# ADR-0013 — Deliberate deviations from the C++ pipeline

- **Status**: Superseded by [ADR-0016](0016-vote-exact.md), [ADR-0017](0017-lmeds-deterministe.md), [ADR-0025](0025-ellipse-growing-strict.md), [ADR-0029](0029-identification-exacte.md), [ADR-0031](0031-fitzgibbon-et-pcg32.md), [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date**: 2026-12-17

> **Update (2026-12-20)** — this ADR is **historical** (rough first draft). Status of each decision: (1) both-sign polarity → reverted, strict vote `-dot ≥ angleVoting` (ADR-0016, 0039); (2) field descent → ADR-0016/0032; (3) SVD → Fitzgibbon (ADR-0031); (4) median filter → LMeDs (ADR-0017); (5) identification → ADR-0029; (6) simplified back-projection → full S6 with `refine_outer_ellipse`; (7) assembly → ADR-0026/0032; (8) angular quality and unapplied heuristic → reverted, `points/perimeter` quality and `rejects_for_insufficient_outer_points` applied (ADR-0025); (9) plausibility guards → **still in effect**. Do not refer to this ADR to describe current behavior.

## Context

Some choices by the C++ team are either performance legacies
(`TODO@…: remove copying`), strong assumptions about gradient polarity, or
expensive algorithms (LM optimization over random cuts). Reproducing them as-is
would hurt robustness, determinism, and simplicity. The priority is
compatibility of **results** (bank, IDs, geometry), not code similarity.

## Decisions

1. **Voting — gradient polarity**: C++ requires `-dot(g1, g2) >= 0` (opposite
   gradients on consecutive rings). We accept both polarities (`abs(dot)`),
   because the orientation depends on the print phase. This removes systematic
   rejection on synthetic markers.
2. **Voting — field descent**: we follow the field pixel by pixel with sign
   flipping, like `gradientDirectionDescent`, but without global debug
   structures or pointers. The `2500` threshold is applied to the squared
   magnitude, as in C++.
3. **Fitting — SVD instead of Fitzgibbon**: non-symmetric eigendecomposition is
   not available in nalgebra; we take the right singular vector associated with
   the smallest singular value of the 6-column design matrix. Equivalent result
   on noisy ellipses, with a single dependency (nalgebra).
4. **Outlier removal**: `INV_GRAD_WEIGHT` weighting and the 60 iterations are
   replaced by median-distance filtering with convergence. Threshold constants
   remain identical (ADR-0008).
5. **Identification**: after an initial attempt using gradient peaks
   (insufficient — the original does not look for peaks), identification was
   rewritten around the **CCTag mechanism**: rectifying the outer ellipse to
   the unit circle, 1D intensity signals along radial cuts, center optimization
   by inter-cut similarity, then matching against the bank's binary profiles
   via the **Orazio distance** and per-cut voting. Direct Euclidean matching in
   `bank.identify()` is kept as API but is no longer used by the pipeline.
   Decision thresholds (normalized cost, cut majority) need further
   calibration: some false positives remain on solid textures.
6. **Back-projection**: uniform scaling is applied to ellipses; fine refitting
   at level 0 would require keeping collections for all levels. Accepted
   simplification for v1, documented as a limitation.
7. **Assembly**: deterministic search for the first compatible segment in the
   circular area, without shared mutable labels.
8. **Quality and rejection heuristic**: CCTag measures quality as a fraction of
   the ellipse perimeter. We use angular coverage (36 bins), which is more
   robust with sampled points. The historical heuristic
   `rejects_for_insufficient_outer_points` is kept in `Params` (for
   compatibility) but **not applied** in the pipeline: with a partial arc, the
   estimated perimeter is too small and would discard real markers. Minimum size
   checks replace it.
9. **Geometric plausibility**: added guards against degenerate conics from SVD
   (center outside the image, infinite axes, median distance too large). C++
   did not have this filter and produced silent exceptions.

## Consequences

- Positive: full determinism, less code, no native dependencies.
- Positive: markers printed with inverted polarity are detected.
- Negative: sub-pixel identification accuracy is lower than the C++ LM
  optimization; to be improved in a later version.
- Negative: the ID is reliable only when all six rings are actually present in
  the candidate's points; otherwise the status is `Unidentified`.

## Follow-up

Deviations 5 and 6 are the priority candidates for v1.1.
