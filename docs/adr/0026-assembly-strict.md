# ADR-0026 — Strict assembly and rings

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

Our assembly was limited to refitting an ellipse on the union of the points,
and our ring construction accepted incomplete groups. CCTag rejects the whole
candidate if a point falls outside the ellipse, is not on the same side of the
center→point line, or if the gradient direction is inconsistent.

## Decision

- Port `isAnotherSegment`: survival only if `S1 + S2 < 6 × SRef`, quality
  < 1.1, final median distance < threshold, and validation of the second
  candidate's rings against the assembled ellipse.
- Restore the strict `addCandidateFlowtoCCTag` in `build_rings`: mandatory
  `before`/`after` link, ellipse membership, same side, gradient check
  `-dir·dot < -0.5`, and presence of all `2N` rings.

## Consequences

- Positive: no more false markers coming from textures.
- Negative: heavily occluded targets may be rejected, as in CCTag.
