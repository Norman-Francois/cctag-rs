# ADR-0042 — Release LTO and single codegen unit profiles

- **Status**: Accepted
- **Date**: 2026-12-22

## Context

The workspace root (`Cargo.toml`) and the standalone binding crates
(`crates/cctag-py/Cargo.toml`, `crates/cctag-c/Cargo.toml`, and
`crates/cctag-wasm/Cargo.toml`) did not define a `[profile.release]` section.
All release builds therefore relied on Cargo's defaults (`lto = false`,
`codegen-units = 16`), missing cross-crate inlining and dead-code elimination
opportunities across `cctag-core`, `nalgebra`, and the binding crates.

## Decision

Add explicit `[profile.release]` settings to each manifest:

- **`Cargo.toml`, `crates/cctag-py/Cargo.toml`, `crates/cctag-c/Cargo.toml`**:
  ```toml
  [profile.release]
  lto = "thin"
  codegen-units = 1
  ```
- **`crates/cctag-wasm/Cargo.toml`**:
  ```toml
  [profile.release]
  lto = true
  codegen-units = 1
  ```
  (Full LTO is enabled for WebAssembly to also reduce the `.wasm` artifact size
  delivered to browsers.)

## Consequences

- **Positive — Runtime & binary size**: Improved cross-crate optimization and
  inlining for CLI, Python wheels, C/C++ libraries, and WebAssembly bundles.
  Combined with [ADR-0040](0040-filtre-dog-separable-f32.md) and
  [ADR-0041](0041-grid-search-lockstep-s7.md), `cctag --release` (median of 3
  runs) measured:
  - `fixtures/golden/01.png`: `641.4 → 252.6 ms` at `-j 1` (**2.54×**,
    `-60.6%`), `178.5 → 109.5 ms` at `-j 0` (**1.63×**, `-38.7%`).
  - `fixtures/golden/02.png`: `660.1 → 268.1 ms` at `-j 1` (**2.46×**,
    `-59.4%`), `182.7 → 122.7 ms` at `-j 0` (**1.49×**, `-32.8%`).
  - Official fixtures produce byte-identical JSON outputs
    (`max_center_delta = 0.000000 px`) between before/after and between `-j 1`
    and `-j 0`.
- **Positive — Zero API or precision impact**: Floating-point semantics and
  public interfaces are unchanged.
- **Negative — Build time**: Release compilation takes moderately longer than
  default profiles due to `lto` and `codegen-units = 1` (no runtime cost).

## Rejected alternatives

- **`lto = "fat"` across all manifests**: substantially longer CI build times
  for multi-platform Python wheels and native release binaries for marginal
  runtime benefit over `lto = "thin"`.
- **Configuring only the root `Cargo.toml`**: standalone crates (`cctag-py`,
  `cctag-c`, `cctag-wasm`) are outside the root workspace and would not inherit
  the release profile.
