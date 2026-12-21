# ADR-0020 — Deduplication by central-ellipse overlap

- **Status**: Accepted
- **Date**: 2026-12-17

> **Update (2026-12-20)** — the final implementation (ADR-0032) applies `update_markers` in **two passes** with `markers_equal` (radius `0.5 × major axis`), then sorts by `id` and center; there is no prior sort by quality. The `1/residual` quality is now wired up (ADR-0022, 0039).

## Context

CCTag calls `update()` twice: `CCTag::isEqual` compares two small central
ellipses (semi-axes equal to half the minor axis of the outer ellipse) and
keeps the marker with the better quality. Our old deduplication (identical `id`
and center within 2 px) did not remove duplicates with different IDs or
multiple detections on the same marker.

## Decision

- Sort markers by descending quality, then ID and center (deterministic order).
- Consider two markers equal if the center of one lies inside the small central
  ellipse of the other, or vice versa.
- Keep the first one (highest quality).

## Consequences

- Positive: behavior matches `CCTag::isEqual`, with no arbitrary pixel
  threshold.
- Negative: quality must be comparable across pyramid levels; the CCTag value
  (`1/residual`) still needs to be wired up after phase 5.
