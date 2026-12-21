> **Note**: English reference documentation (last synchronized: 2026-12-20).

# TAD — Technical Architecture Document

**Project**: CCTag Rust · **Version**: 0.5 · **Date**: 2026-12-19

## 1. Purpose and Scope

This document describes the architecture of the Rust port of CCTag (`alicevision/CCTag`, commit
`76f79a21d40cb311842947777b6dc59d3a9cc759`). It covers the workspace structure, the data flow
of the S1–S7 detection pipeline, data structures, performance strategy, and
step-by-step validation at ≥ 99.9%. Individual decisions are detailed in the
[ADRs](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/README.md).

**Out of scope for v1**: CUDA/GPU support, real-time video reading (the Python bindings `cctag-py` / `cctag-rs` are now provided separately outside the default Cargo workspace, see ADR-0038).

## 2. Context

CCTag identifies markers composed of `N` concentric rings bounded by `2N`
circles. Under perspective, these circles become `2N` ellipses sharing the **same image center**.
Identity is encoded in the **thickness ratios** of the rings, matched against a signature
bank (32 entries `0..31` for 3 rings, 128 entries `0..127` for 4).

The reference pipeline (C++, `alicevision/CCTag`) is:

```
grayscale image
  → S1: bilinear INTER_LINEAR pyramid (coarse-to-fine processing)
  → S2: Canny 9x9 + thinning LUT → EdgePointCollection (x, y, dx, dy)
  → S3: Bresenham field descent + voting over 2N-1 jumps → seeds
  → S4: local convex linking + children + LMeDs (Pcg32) + ellipse growing + Fitzgibbon
  → S5: assembly (max score + isAnotherSegment) + strict addCandidateFlowtoCCTag + validation
  → S6: full-resolution reprojection (horizontal scan + LMeDs + Fitzgibbon)
  → S7: radial cuts (true Canny gradients), conditioned grid, Orazio log-sum-exp,
        normalized concentric ellipses, 2-pass isEqual deduplication → 0-based IDs
```

## 3. Guiding Principles

1. **Functional compatibility and intentional improvement**: the bank, thresholds, and S1–S7 algorithms are
   reproduced identically (`f32`) to decode the official markers (ADR-0003, ADR-0030–0033), with a
   consistent pixel-origin correction at `L=0` (removal of the asymmetric `+0.5` from `CCTag.hpp:89`, ADR-0035)
   and the S2–S7 parity and `Params` validation fixes (ADR-0039).
2. **Pure Rust**: `image`, `nalgebra`, `thiserror`, `serde` in `cctag-core` (embedded `Pcg32` with no
   `rand` dependency — ADR-0031), with optional `rayon` parallelism (`parallel` feature enabled by
   default, disableable via `--no-default-features` — ADR-0036); `imageproc` only in dev and CLI (ADR-0002, ADR-0014).
3. **Determinism**: no mutable global state, local `Pcg32` seeded by `Params::seed = 271828`,
   stable processing order (ADR-0004, ADR-0005, ADR-0031).
4. **Stable, flat API**: `core` exposes data structs and slices,
   never generic types or traits in its public signature (ADR-0001).
5. **Isolation of legacy heuristics**: historical heuristics required for
   compatibility are preserved but grouped and named (ADR-0008).

## 4. Workspace Overview

| Crate | Role | Notable dependencies |
|-------|------|----------------------|
| `cctag-core` | library: types, parameters, bank, generator, S1–S7 pipeline | `image`, `nalgebra`, `thiserror`, `serde`, `rayon` (optional); zero-dependency `overlay` feature |
| `cctag-cli` | binary: image/batch I/O, target generation, JSON/CSV/overlay/stats | `cctag-core` (`overlay`), `clap`, `rayon`, `serde`, `serde_json` |
| `cctag-py` *(excluded from default workspace)* | Python bindings `cctag` (PyO3 + `rust-numpy`, `abi3-py39`) | `cctag-core` (`parallel`, `overlay`), `pyo3`, `numpy`, `image` |

Inter-crate dependencies: `cctag-cli → cctag-core` and `cctag-py → cctag-core`. The core knows nothing about the CLI or Python.

## 5. Layered Architecture

```
┌─────────────────────────────────────────────────────────────┐
│ Public API (lib.rs)   detect(GrayImage, &Params) -> Result  │
├─────────────────────────────────────────────────────────────┤
│ identify/   cuts (OuterPoint) · grid · Orazio 0-based       │
│ detect/     vote · flow · fitting (Fitzgibbon/Pcg32) ·      │
│             assemble (LevelMarker) · reproject · pipeline   │
│ image/      INTER_LINEAR pyramid · Canny 9x9 · EdgePoints   │
├─────────────────────────────────────────────────────────────┤
│ geom/       Point2 · EdgePoint · Ellipse (norm. from_conic) │
│ bank.rs     ratio tables + identify() (1-based)             │
│ params.rs   Parameters (defaults from Params.hpp)           │
└─────────────────────────────────────────────────────────────┘
```

Each layer depends only on lower layers. Stages S1–S7 are independent
modules, inspectable via the `dump_stages` example.

## 6. Key Data Structures

- `GrayImage`: `image::GrayImage` (`ImageBuffer<Luma<u8>, Vec<u8>>`).
- `Point2`: `{ x: f32, y: f32 }` — no homogeneous `w` coordinate (ADR-0007).
- `EdgePoint`: position, gradient `(gx, gy)`, magnitude, received votes, field length.
  Stored in `EdgePointCollection` indexed with a compact `u32` grid (`u32::MAX` = empty, `4 B/px`, ADR-0010, ADR-0036).
- `Ellipse`: center, semi-axes `a ≥ b`, angle, derived 3×3 conic form, `from_conic`
  normalized per `computeParameters`, `rasterize_perimeter`, `is_in_ellipse` (ADR-0007, ADR-0030).
- `Candidate` / `LevelMarker`: intermediate S4–S5 state per pyramid level.
- `OuterPoint`: `{ pos: Point2, grad: Point2 }` preserving the true Canny gradient for S7.
- `DetectedMarker`: **0-based** ID (`0..31` / `0..127`, ADR-0033), center, 2N ellipses,
  homography, quality, typed status (ADR-0009).
- `Params`: all parameters from `Params.hpp` (`seed = 271828`), plus `num_threads: Option<usize>` and
  `max_concurrent_images: usize` (default `2`), serializable via `serde` (ADR-0004, ADR-0036).
- `MarkerBank`: embedded `Vec<[f32; 5]>` / `Vec<[f32; 7]>`, Euclidean `identify()` (1-based).

## 7. Public API

```rust
pub fn detect(image: &GrayImage, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_with_bank(image: &GrayImage, params: &Params, bank: &MarkerBank)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_file(path: impl AsRef<Path>, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_image(image: &DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_gray(data: &[u8], width: u32, height: u32, stride: usize, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_rgb(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_bgr(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_rgba(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_bgra(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn color_buffer_to_gray(data: &[u8], width: u32, height: u32, channels: usize, bgr: bool)
    -> Result<GrayImage>;
pub fn detect_batch(images: &[&GrayImage], params: &Params)
    -> Result<Vec<Result<Vec<DetectedMarker>>>>;
pub fn detect_batch_with_bank(images: &[&GrayImage], params: &Params, bank: &MarkerBank)
    -> Result<Vec<Result<Vec<DetectedMarker>>>>;
pub fn render_marker_gray(id: usize, n_crowns: usize, size_px: u32, margin_ratio: f32)
    -> Result<GrayImage>;
pub fn render_marker_gray_with_cross(id: usize, n_crowns: usize, size_px: u32, margin_ratio: f32, add_cross: bool)
    -> Result<GrayImage>;
pub fn render_marker_svg(id: usize, n_crowns: usize, outer_radius_mm: f32, margin_mm: f32, show_id_label: bool)
    -> Result<String>;
pub fn render_marker_svg_with_cross(id: usize, n_crowns: usize, outer_radius_mm: f32, margin_mm: f32, show_id_label: bool, add_cross: bool)
    -> Result<String>;
```

Public types: `Params`, `MarkerBank`, `DetectedMarker`, `DetectionStatus`, `CctagError`,
`Ellipse`, `Point2`. No lifetime, generic, or trait object appears in these signatures:
a future `cctag-ffi` crate can expose `extern "C"` functions and then PyO3/extendr
without modifying the core.

## 8. Performance

- `f32` everywhere: matches Eigen and enables efficient SIMD (ADR-0003).
- Exact Canny 9x9, Bresenham field descent, and bilinear pyramid: exact fidelity
  to the oracle (ADR-0014, ADR-0016).
- Outliers filtered by deterministic LMeDs with a local `Pcg32` seeded by `Params::seed`
  (ADR-0017, ADR-0031).
- Points referenced by `u32` indices in contiguous `Vec`s: no raw pointers,
  better cache locality (ADR-0010).
- Deterministic CPU parallelism (`rayon`, ADR-0036) configurable/bounded via `Params::num_threads` and
  `Params::max_concurrent_images` (default `2`): row parallelism in S1 (`downsample_2`) and S2
  (`filter_9x9`, magnitude, thinning), parallel + ordered `0..n` reduction in S3 (`vote`), and parallel
  S7 (`identify_prepared`), with bit-exact identical output to sequential execution.
- 24 MP RAM control: `EdgePointCollection` grid at `4 B/px`, level-by-level processing with no image/map clones,
  immediate drop of S2/pyramid buffers → peak RSS `~760 MiB` on a 24 MP photo (`2.10 s` vs `7.06 s` at `-j 1`,
  `3.37×`) and `~2.45 GiB` in 24 MP batch (`~1.45 s/image`).
- Thresholds and constants are named associated items on `Params` (ADR-0008).

## 9. Testing and Validation

- **Unit tests** (`cctag-core`): bank, conic normalization, Fitzgibbon (imaginary ellipse rejection),
  `Pcg32`, LMeDs (including perfect ellipses), Canny (thinned border), voting (`field_descent`, `angle_ok`, partial
  chains rejected, unique seeds), convex linking, S6 reprojection, cuts/`sample_cut_length`, Orazio,
  `update_markers` deduplication (including localization-only mode), `Params::validate`, and `overlay` (ADR-0039).
- **Synthetic tests** (`crates/cctag-core/tests/synthetic.rs`): exact generation `r_i = r_outer / ratio`,
  0-based ID verification, center `< 0.6 px`, 6 ellipses, and `8×8` supersampled ground truth
  (`L=0` `< 0.16 px` and multi-level `< 0.20 px`, ADR-0035, ADR-0039).
- **Golden tests** (`crates/cctag-core/tests/golden_images.rs`): validation on `fixtures/golden/01.png`
  (5/5 markers: IDs `[0, 15, 16, 19, 20]`, mean error `0.2074 px`) and `02.png` (6/6 markers:
  IDs `[6, 11, 16, 17, 22, 25]`, mean error `0.2436 px`), plus bit-exact sequential/parallel parity.
- **Step-by-step oracle** (ADR-0012, ADR-0015, ADR-0034, [oracle-validation.md](oracle-validation.md)):
  `scripts/compare_stages.py` and `scripts/compare.py` verify:
  - S1 (pyramid): `1.00000` across all levels (`01.png` and `02.png`);
  - S2 (Canny `dx`/`dy`/`edges`): `1.00000` across all levels;
  - S3 (`before`/`after`/`votes`/`seeds`): `1.0000` across all levels;
  - S5 (markers per level): identical counts (`4,5,0,0` and `6,3,1,0`);
  - S7 (reliable markers): precision `1.0000`, recall `1.0000`, max center error `0.35 px` (`01.png`)
    and `0.38 px` (`02.png`, including the intentional `-0.5 px` offset at `L=0` from ADR-0035).

## 10. Future Evolutions

1. `cctag-ffi` (C) / `extendr` (R) bindings, complementing the Python binding `cctag-py` (ADR-0038).
2. Detection parameters exposed via `serde` (CLI → config file).
3. Optional GPU backend plugged behind the `image/` module without modifying the pipeline.

## 11. Fidelity Roadmap

| Phase | Content | Status |
|-------|---------|--------|
| 0 | Oracle and metrics (`scripts/compare.py`, [oracle-validation.md](oracle-validation.md), official fixtures) | ✅ |
| 1 | Exact Canny 9x9, L2 magnitude, `*256` thresholds, thinning LUT, `INTER_LINEAR` pyramid | ✅ |
| 2 | Faithful voting: `gradientDirectionDescent` / `updateXY`, full chains | ✅ |
| 3 | Flow components: `Pcg32`, LMeDs, Fitzgibbon, ellipse growing, `addCandidateFlowtoCCTag` | ✅ |
| 4 | Faithful full-resolution reprojection (`select_edge_points_in_hull`) | ✅ |
| 5 | Exact cuts (`OuterPoint`), conditioned grid, normalized `from_conic`, Orazio | ✅ |
| 6 | Assembly (`max score`), 2-pass `isEqual` deduplication, 0-based IDs | ✅ |
| 7 | Step-by-step calibration ≥ 99.9% (`compare_stages.py`, `compare.py`, golden tests) | ✅ |
| 8 | Deterministic CPU parallelism (`rayon`), batch API, multi-file CLI, and RAM control | ✅ |

## 12. ADRs and Related Documentation

- Architecture Decision Records index: [docs/adr/README.md](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/README.md).
- User & CLI documentation: [user-guide.md](user-guide.md).
- Rust developer guide: [rust-api-guide.md](rust-api-guide.md).
- Python developer guide: [python-api-guide.md](python-api-guide.md).
- Reference of the 33 parameters: [parameter-reference.md](parameter-reference.md).
- Mathematical detail & S1–S7 engineering: [algorithm-internals.md](algorithm-internals.md).
- Web documentation generated via `cargo doc --no-deps --workspace --open`.
