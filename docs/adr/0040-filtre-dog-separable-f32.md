# ADR-0040 — Strip-based rank-1 separable 9x9 DoG gradient in `f32`

- **Status**: Accepted
- **Date**: 2026-12-22

## Context

In S2 (`crates/cctag-core/src/image/canny.rs`), `filter_9x9` evaluated the 9×9
derivative-of-Gaussian correlation directly in 2D (~72 non-zero taps per output
pixel), invoked twice per pyramid layer (`dx` and `dy`). As already noted in
[ADR-0014](0014-canny-exact.md), this non-separable convolution carried a high
CPU cost even though `KERNEL_DX` is exactly rank-1 (`K[r][c] = G[r] * D[c]`,
and `KERNEL_DY = KERNEL_DX^T`).

## Decision

1. **Factor `KERNEL_DX` into 1D kernels** (`image/canny_tables.rs`):
   - Add `KERNEL_G_1D: [f32; 5]` for the even Gaussian factor (offsets `0..=4`,
     with `G[-k] = G[k]`).
   - Add `KERNEL_D_1D: [f32; 4]` for the odd derivative factor (offsets `1..=4`,
     with `D[0] = 0` and `D[-k] = -D[k]`).
   - Keep `KERNEL_DX` under `#[cfg(test)]` so unit tests verify the rank-1
     factorization (`< 1e-7`) against the original 2D table.
2. **Replace `filter_9x9` with `gradients_separable_9x9`** (`image/canny.rs`):
   - Process output rows in strips of `STRIP_H = 64` rows so per-thread
     intermediate buffers (`h_g`, `h_d`) stay cache-resident and memory-bounded
     on 24+ MP images ([ADR-0036](0036-parallelisme-cpu-rayon.md)).
   - **Pass 1 (horizontal)**: read each source row once and write both `h_g`
     (symmetric `G`) and `h_d` (antisymmetric `D`) using a branchless interior
     loop for `4 <= x < w - 4` and clamped border loops otherwise.
   - **Pass 2 (vertical)**: apply `G` vertically to `h_d` for `dx` and `D`
     vertically to `h_g` for `dy`, then quantize both to `i16` via
     `round_ties_even` and clamp.
   - Parallelize across strips via `rayon` when `parallel` is enabled. Because
     every pixel uses the exact same horizontal and vertical summation order
     regardless of strip boundaries, sequential (`-j 1`) and parallel (`-j N`)
     runs remain bit-for-bit identical.
3. **Retain `f32` arithmetic** ([ADR-0003](0003-compatibilite-f32.md)), using
   symmetric/antisymmetric regrouping (`p[+k] ± p[-k]`).

## Consequences

- **Positive — Performance**: ~4× fewer multiply-accumulate operations per
  pixel, single read pass over each source row, and strong auto-vectorization
  across contiguous rows.
- **Positive — Memory & Determinism**: Per-thread scratch memory stays bounded
  to `(STRIP_H + 8) * width * 8 bytes`; `-j 1` and `-j N` produce bit-identical
  `(dx, dy)` buffers.
- **Positive — Portability**: 100% safe Rust with zero public API or binding
  changes.
- **Precision note**: Because IEEE 754 floating-point addition and
  multiplication are not associative/distributive, factoring the 2D sum into two
  1D symmetric/antisymmetric sums can differ by ~1e-6 (1–2 ULP), which can at
  most flip `dx`/`dy` by `±1` LSB on rare exact `.5` rounding ties prior to
  `i16` quantization. Unit tests verify `<= 1` LSB across tiny, even, and odd
  image dimensions, and official fixtures `01.png` / `02.png` show
  `0.000000 px` center delta and byte-identical JSON output.

## Rejected alternatives

- **`f64` intermediate buffers**: unnecessary for `u8` inputs and
  `i16`-quantized outputs; halves SIMD lane throughput compared to `f32`
  without improving final localization accuracy.
- **Full-image intermediate `h_g`/`h_d` planes**: simpler indexing, but
  increases peak RSS substantially on 24+ MP images and hurts cache locality.
- **Architecture-specific `unsafe` SIMD intrinsics (NEON/AVX2)**: deferred to
  preserve portability, simplify auditing, and keep `#![forbid(unsafe_code)]`
  compatibility in downstream crates such as `cctag-wasm`.
