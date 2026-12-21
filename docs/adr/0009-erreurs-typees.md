# ADR-0009 — Typed errors instead of exceptions and codes

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

The C++ mixes `throw std::runtime_error("Unable to identify marker")`,
`cv::Exception`, silent `catch (...)` blocks and an integer `status` carried by `CCTag`
(`id_reliable`, `no_selected_cuts`, …). Callers cannot programmatically
distinguish failure causes, and errors are often swallowed.

## Decision

- `CctagError` (via `thiserror`) enumerates the public errors: `InvalidImage`,
  `Bank`, `EllipseFitting`, `Identification`, `Io`, `Config`.
- A marker's status is a `DetectionStatus` enum (`Reliable`, `Rejected`,
  `NoSelectedCuts`, `Unidentified`) and is part of `DetectedMarker`.
- No `catch (...)` equivalent: errors propagate up to the caller, except for the
  expected failures of a candidate (bad fitting), which are internal `Result` values
  and not exceptions.

## Consequences

- Positive: the caller (CLI, Python, R) can react in a fine-grained way.
- Positive: rejected candidates are counted in the debug metrics instead of
  being silently ignored.
- Negative: more `?`/`map_err` to write in the pipeline.

## Rejected alternatives

- **Keeping an integer error code**: faithful to the C++ but a poor API for typed
  bindings.
