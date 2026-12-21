# ADR-0028 — Rings: strict validation first, numerical fallback

- **Status**: Superseded by [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date**: 2026-12-18

> **Update (2026-12-20)** — the relaxed fallback (`strict = false`) has been **removed**: `add_candidate_flow_to_cctag` rejects strictly (ADR-0032).

## Context

ADR-0026 imposes the strict checks of `addCandidateFlowtoCCTag`. On real
images, our outer ellipse obtained from an SVD fit and our integer edge points
do not always satisfy `isInEllipse` in the strict sense: the conic value
exceeds zero by a few tenths, which eliminated all markers, including those
visible in the user's photo.

## Decision

- Try strict validation first (`strict = true`): complete `2N` rings, strict
  membership, same side, gradient check.
- If it fails, attempt a relaxed validation (`strict = false`):
  - missing links → stop at the ring reached;
  - radial tolerance of 20 px² on membership;
  - at least two non-empty rings are enough.
- The fallback is documented as a numerical tolerance, not an algorithm
  change: the goal remains CCTag's output.

## Consequences

- Positive: real markers are no longer all rejected.
- Negative: some imperfect candidates may survive; phase 7 (calibration with
  the oracle) will have to decide whether the fallback should be tightened.
