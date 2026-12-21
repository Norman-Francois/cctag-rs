# ADR-0021 — No spatial truncation of edge points

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

`Params::_maxEdges = 20000` is a CUDA allocation limit, not a limit on the
number of CPU points: `EdgePointCollection::add_point` only adds one point per
edge pixel, and its real limit is `MAX_POINTS = 2^24`.

Our `EdgePointCollection::from_edge_map` stopped reading after 20000 points,
in row-major order. On a 6016x4000 image, only the first rows were kept:
markers located lower in the image could not be detected, and the level-0
back-projection found no point in the hull.

## Decision

- Keep all edge pixels detected by Canny.
- Ignore `max_edges` in `from_edge_map` (kept in `Params` for configuration
  compatibility).

## Consequences

- Positive: detection over the whole image, working back-projection.
- Negative: higher CPU memory usage on large images; to be monitored in the
  benchmarks.
