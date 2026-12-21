# ADR-0034 — Standalone C++ oracle harness and step-by-step validation at 99.9%

- **Status**: Accepted — complements ADR-0012 and ADR-0015
- **Date**: 2026-12-18

## Context

Building the `./detection` binary of `alicevision/CCTag` requires OpenCV, Eigen and Boost, which are absent from the standard environment. Still, each step S1–S7 had to be verified individually (not just the final output) at ≥ 99.9%.

## Decision

- Use a standalone C++ harness outside the repository (`/tmp/cctag_oracle/oracle.cpp` + `linalg.hpp` + `pcg_random.hpp` taken from `alicevision/CCTag`) that faithfully runs S1–S7 and exports the intermediate binary/JSON outputs per pyramid level.
- Add the example `crates/cctag-core/examples/dump_stages.rs` on the Rust side (without bloating the public API of `cctag-core`) and the script `scripts/compare_stages.py` comparing S1 (`uint8`), S2 (`dx/dy/edges`), S3 (`before/after/votes/seeds`), S4/S5 (candidates) and S7 (markers, centers, semi-axes).
- Anchor the verified oracle results in `crates/cctag-core/tests/golden_images.rs` and `tests/synthetic.rs` for continuous integration without a C++ dependency.

## Consequences

- Positive: automated, reproducible validation of each step S1–S7 at ≥ 99.9%, while keeping `cargo test` 100% pure Rust (ADR-0002, ADR-0012).
- Negative: the `dump_stages` example must be kept in sync if the internal structure of the `detection` modules evolves.
