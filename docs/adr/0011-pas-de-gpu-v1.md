# ADR-0011 — No GPU in v1, decoupled architecture

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

CCTag provides a real-time CUDA pipeline in addition to the CPU pipeline, with
`TagPipe`, pinned buffers and global `cudaPipelines` variables. The current port
first targets robustness, compatibility and clean bindings.

## Decision

v1 implements only the CPU pipeline. Stages S1–S7 are separate modules
taking buffers as input/output, so that a GPU backend can be
substituted behind `image/` without modifying `detect/` or `identify/`.

## Consequences

- Positive: no CUDA SDK, reproducible builds, simple tests.
- Positive: the backend/algorithm boundary is explicit.
- Negative: no real-time Full HD in v1; `rayon` nevertheless provides CPU
  parallelism on the independent stages.

## Rejected alternatives

- **Integrating CUDA from v1**: explosion of complexity (memory management, synchronization,
  tests) and incompatibility with the bindings goal.
