# ADR-0005 — Determinism: local RNG and stable processing order

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

The C++ uses `tbb::parallel_for` with static mutexes (`G_SortMutex`,
`G_InsertMutex`, `G_UpdateMutex`) to insert candidates and assign labels.
Insertion order therefore depends on scheduling. A global `std::srand(1)` is also called
at the start of detection. Two runs can produce differently ordered lists,
or even different labels.

## Decision

- No global RNG: if a stage needs randomness (cut selection), it receives a
  local generator seeded explicitly (seed derived from `Params` or supplied).
- Candidates are collected in a `Vec`, then **sorted deterministically** by
  decreasing score with explicit tie-breaking criteria (seed position).
- `rayon` parallelism is limited to side-effect-free computations; every reduction
  is ordered by seed index, not by completion order.
- Segment labels are assigned in the deterministic order of the retained candidates.

## Consequences

- Positive: bit-for-bit reproducibility of results, essential for tests.
- Positive: global mutexes and the associated contention are removed.
- Negative: slight sorting overhead (negligible compared to ellipse fitting).

## Rejected alternatives

- **Reproducing TBB + mutexes**: non-reproducible behavior, contrary to
  the robustness goal.
