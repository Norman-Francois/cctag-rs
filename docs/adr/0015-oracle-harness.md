# ADR-0015 — Oracle-driven comparison harness

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

To target 99.9% agreement with CCTag, the discrepancy must be measured
reproducibly. The user does not provide the C++ output on their photo; the
validation set therefore consists of the official `sample/*.png` images and
synthetic markers generated from the exact bank.

## Decision

- Add `scripts/compare.py` which parses:
  - `x y id status` lines from the C++ tool (`status == 1` = reliable);
  - JSON output from `cctag-cli --json`.
- Metrics: precision, recall, ID agreement, maximum center error with a
  configurable tolerance (5 px by default).
- The C++ tool remains external to the workspace and is never invoked by CI
  tests (consistent with ADR-0012).

## Consequences

- Positive: each phase can be validated with a before/after measurement.
- Positive: the script works with no Python dependencies other than the
  standard library.
- Negative: requires building the C++ tool separately to produce the oracle.

## Rejected alternatives

- **Visually comparing overlays**: unmeasurable and not reproducible.
- **Integrating the C++ executable into tests**: native dependency forbidden.
