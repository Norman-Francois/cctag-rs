# ADR-0018 — Circle-growing fallback

- **Status**: Superseded by [ADR-0025](0025-ellipse-growing-strict.md), then [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date**: 2026-12-17

## Context

C++ ellipse growing alternates ellipse fitting and growing inside an elliptic
hull. Our first draft uses an SVD fit followed by a median-distance filter; on
very partial arcs, it fails ("no plausible conic") or produces a radius that is
too small, causing `addCandidateFlowtoCCTag` to reject inner-ring points.

## Decision

- When ellipse fitting fails, fit a **circle** to the filtered points and grow
  it iteratively inside the elliptic hull (`ellipseGrowingEllipticHullWidth`
  margin), with the same gradient check as ellipse growing.
- Use the same widened hull for the inner-ring point membership test.

## Consequences

- Positive: partially visible candidates keep their rings.
- Negative: the ellipse shape is approximated by a circle in this case;
  acceptable for localization, since identification subsequently uses the
  optimized homography.
