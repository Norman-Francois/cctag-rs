# ADR-0019 — Exact homography for cut rectification

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

Affine rectification (`to_canonical` / `from_canonical`) assumes an ellipse
viewed at a small angle. Markers in the user's photo are strongly tilted:
rectified signals do not coincide across cuts, causing center optimization and
identification to fail.

CCTag computes a plane → image homography from the canonical form of the conic
and the imaged center (`computeHomographyFromEllipseAndImagedCenter`).

## Decision

- Replace affine rectification with CCTag's canonical homography.
- Project each cut's endpoint into the canonical plane using the inverse
  homography, then sample the signal along the segment from the origin to that
  point.
- Keep center optimization by inter-cut similarity.

## Consequences

- Positive: cuts are comparable even under strong perspective.
- Negative: one 3×3 inverse per center hypothesis (25 per marker), acceptable
  compared to the cost of voting and LMeDs.
