# ADR-0012 — Synthetic tests + C++ oracle outside production

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

Validating a geometric detector requires controlled cases (perfect ellipses,
noise, occlusion) and real cases (images from the C++ project's `sample/`). The
C++ implementation serves as the reference but must not become a dependency of the Rust project.

## Decision

- Unit tests on synthetic images generated within the tests (ellipses drawn
  with `imageproc::draw`), with expected analytical values.
- Golden tests on images in `fixtures/`: number of markers, IDs, tolerances
  on centers.
- The C++ oracle is run manually during development to calibrate thresholds and
  compare metrics; it is not in `Cargo.toml`, not in CI, and its
  outputs are not rigid expected files (tolerances are documented).
- A determinism test compares two runs of the core with the same inputs.

## Consequences

- Positive: 100% Rust CI, fast, with no OpenCV/CUDA installation.
- Positive: known discrepancies are documented as tolerances rather than hidden.
- Negative: requires maintaining a few versioned fixture images.

## Rejected alternatives

- **Golden-only tests on real images**: poor diagnostics when a stage
  fails.
- **Depending on the C++ executable in CI**: fragile and contrary to ADR-0002.
