# ADR-0002 — 100% Rust dependencies, no native OpenCV in the core

- **Status**: Accepted
- **Date**: 2026-12-17

> **Update (2026-12-20)** — the dependency list below is historical. `imageproc` was removed from the core (ADR-0014) and from the CLI (ADR-0037); `rand` was replaced by a local `Pcg32` (ADR-0031). Current core dependencies: `image`, `nalgebra`, `thiserror`, and optionally `rayon`, `serde`, `pdf-writer`. The principle (100% Rust, C++ oracle outside CI) still holds.

## Context

The original C++ depends on OpenCV (`cv::Mat`, Canny, morphology), Boost, TBB and
optionally CUDA. These native dependencies complicate deployment and bindings,
and give up Rust's guarantees (memory safety, reproducible builds).

## Decision

The core uses **only** Rust crates:

- `image`: image decoding/encoding and buffers;
- `imageproc`: filtering, gradient, morphology and NMS primitives;
- `nalgebra`: linear algebra (SVD, eigen, linear systems);
- `rayon`: data parallelism;
- `thiserror`, `serde`, `rand`: errors, configuration, local RNG.

OpenCV is allowed **only as a development oracle**, outside the workspace and outside
CI (ADR-0012).

## Consequences

- Positive: `cargo build` is enough, no system SDK; cross-compilation and WASM are possible.
- Positive: Python/R bindings without a cross-cutting native dependency.
- Negative: `imageproc`'s Canny is not bit-identical to OpenCV's; thresholds must be recalibrated
  (ADR-0006).
- Negative: some primitives (LM, constrained conic fitting) still have to be written,
  isolated in dedicated modules.

## Rejected alternatives

- **`opencv` crate (bindings)**: maximum fidelity but a heavy system dependency, and
  incompatible with the portability goal.
- **Rewriting all primitives**: high cost and risk of errors; the chosen crates
  are mature and well tested.
