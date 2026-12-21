# ADR-0041 — 25-point lock-step S7 grid search and `h_inv` hoisting

- **Status**: Accepted
- **Date**: 2026-12-22

## Context

Profiling S7 (`crates/cctag-core/src/identify/optimize.rs`) highlighted two
avoidable overheads inside `optimize_one_step`:

- The default 5×5 grid search evaluated each of the 25 candidate centers
  sequentially, creating a single latency-bound floating-point accumulation
  chain (`total += d * d`) across all cut pairs and samples.
- `rectify_signal` recomputed `h.try_inverse()` for every radial cut, even
  though the homography `h` is constant across all cuts of a given candidate.

## Decision

1. **Hoist `h.try_inverse()` per homography** (`identify/optimize.rs`):
   - Introduce `rectify_signal_with_inv` taking `h_inv: Option<&Matrix3<f32>>`
     and compute `h.try_inverse()` once in `rectify_all` instead of once per
     cut.
2. **Batch the default 5×5 grid in lock-step** (`optimize_one_step_batched_25`):
   - When `points.len() == 25`, precompute valid `(point, h, h_inv)` candidates
     and sample their cut signals into a flat buffer laid out as
     `signals[(c * n + k) * 25 + p]`, keeping candidate lanes `p ∈ 0..25`
     contiguous for LLVM auto-vectorization.
   - Maintain a `valid` mask (`n_cuts * 25`) matching `rectify_signal`'s
     `out_of_bounds` semantics.
   - Accumulate `totals[p]` across all pairs `(i, j)` and samples `k` in the
     exact same order using a per-pair mask
     (`if pair_mask[p] { d * d } else { 0.0 }`), and select the best candidate
     with strict `<` comparison to preserve tie-breaking order.
3. **Keep `optimize_one_step_scalar` as fallback** whenever `points.len() != 25`
   (custom `imaged_center_n_grid_sample` values).

## Consequences

- **Positive — Performance**: Breaks the single-chain FP accumulation latency
  and avoids redundant 3×3 matrix inversions across cuts in safe, portable Rust.
- **Positive — Exact parity**: Results are **bit-identical** (`to_bits()`) to
  the scalar implementation for `center`, `homography`, and `cost`, verified by
  a dedicated unit test exercising both valid and `out_of_bounds` cuts.
- **Positive — API & Bindings**: Zero changes to public APIs, CLI, Python, C,
  or WASM bindings; no `unsafe` code added.

## Rejected alternatives

- **Architecture-specific `unsafe` SIMD intrinsics (NEON/AVX2)**: deferred
  because contiguous `[25]` layout allows LLVM to auto-vectorize cleanly across
  x86_64, ARM64, and WASM while keeping safe Rust.
- **Stateful `Detector::detect(&mut self)` with persistent scratch buffers**:
  would break the immutable `&self` / `Sync` contract across Rust, `cctag-c`
  thread-safety, and concurrent `cctag-py` batches, and retain large memory
  after processing 24+ MP images. If needed later for video streaming, it
  should be introduced as an opt-in workspace parameter
  (`detect_with_workspace(&self, image, &mut ws)`).
