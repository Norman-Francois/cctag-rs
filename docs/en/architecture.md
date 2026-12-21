# Architecture & Internals

This page explains how `cctag-rs` turns a grayscale image into sub-pixel marker detections, why outputs are **bit-for-bit deterministic** across thread counts, how peak RAM stays bounded on 24+ MP images, and where to read the full set of **39 Architecture Decision Records**.

---

## 1. The S1–S7 Pipeline at a Glance

```mermaid
flowchart LR
    IMG["Grayscale Image (u8)"] --> S1["S1: INTER_LINEAR Pyramid"]
    S1 -->|"L = L-1 .. 0"| S2["S2: 9x9 Canny + Thinning LUT"]
    S2 --> S3["S3: Bresenham Field-Line Vote"]
    S3 --> S4["S4: Convex Link + LMeDs (Pcg32) + Fitzgibbon"]
    S4 --> S5["S5: Assembly + Ring Validation"]
    S5 -->|"drop EdgeMap & pyramid"| S6["S6: Level-0 Reprojection"]
    S6 -->|"drop level0"| S7["S7: Radial Cuts + Homography Grid + Orazio"]
    S7 --> DEDUP["2-pass Deduplication"]
    DEDUP --> OUT["Vec<DetectedMarker> (0-based IDs)"]
```

### Step-by-Step Intuition

1. **S1 — Multi-Resolution Pyramid (`image/pyramid.rs`)**: downsamples the image by powers of two (`scale = 2^L`) using OpenCV-exact `INTER_LINEAR` coordinates (`round_ties_even`). Detecting across layers lets the same algorithm find tiny distant targets (at `L = 0`) and huge close-up targets (at `L = 3, 4`).
2. **S2 — Exact `9×9` Canny & Thinning (`image/canny.rs`, `edges.rs`)**: computes `dx`/`dy` gradients with the exact upstream `9×9` kernels (accumulated strictly in `(ky, kx)` order for `0 ULP` consistency), applies L2 magnitude, non-maximum suppression, 8-connected hysteresis, and 2-pass thinning LUTs. Surviving edge pixels are indexed into a compact `4 B/px` lookup grid (`u32::MAX` = empty).
3. **S3 — Bresenham Field-Line Voting (`detect/vote.rs`)**: walks along signed gradient directions up to `dist_search` pixels looking for `2N - 1` alternating black/white edge transitions. Complete chains cast a vote for the innermost seed edge point. Seeds are sorted deterministically by descending vote count.
4. **S4 — Convex Linking, LMeDs & Fitzgibbon (`detect/flow.rs`, `fitting.rs`)**: links edge points along inner elliptic arcs, rejects outliers with deterministic **LMeDs** powered by a local `Pcg32` PRNG (seed `271_828`, zero global state), and fits ellipses directly with Fitzgibbon / Halir–Flusser.
5. **S5 — Assembly & Strict Geometric Validation (`detect/assemble.rs`)**: optionally pairs complementary arcs (`search_for_another_segment`), constructs all `2N` concentric rings, and checks `REAL_SIZE_REJECTION` and semi-axis ratios (`a / b ∈ [0.125, 8.0]`).
6. **S6 — Full-Resolution Reprojection (`detect/reproject.rs`)**: for markers initially detected on coarser layers (`L > 0`), reprojects the outer ellipse back onto the crisp level-0 edge map inside a narrow elliptic corridor, refits with LMeDs + Fitzgibbon, and refines the outer contour.
7. **S7 — Radial Cuts, Homography Grid & Orazio Identification (`identify/`)**: samples radial cuts along the rectified marker plane, optimizes the imaged center on a conditioned `5×5` grid minimizing cross-cut variance, and scores candidate IDs with the robust asymmetric **Orazio** log-sum-exp matcher. Finally, a 2-pass deduplication keeps the highest-quality overlapping detection and sorts deterministically by `(id, center.x, center.y)`.

---

## 2. Level-0 Pixel Origin Fix (ADR-0035)

In upstream `alicevision/CCTag`, markers detected at full resolution (`L = 0`) include a legacy `+0.5 px` offset (`// todo@Lilian: + 0.5f`), while markers detected at `L > 0` and reprojected in S6 use OpenCV's pixel-center convention (`+0.0 px`).

In **`cctag-rs`**, [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md) removes that `+0.5 px` jump at `L = 0` so **every pyramid layer shares one unified OpenCV coordinate frame**:

- Synthetic ground-truth center error drops to **`0.021–0.131 px`** across circles, tilted ellipses, and off-center targets.
- Against the C++ oracle on official fixtures `01.png` and `02.png`, precision and recall are both **`1.0000`** (`11/11` markers), with max residual center delta `0.35–0.38 px` attributable to the legacy `+0.5 px` shift.

---

## 3. Bit-for-Bit Rayon Determinism (ADR-0036)

Parallelism must never change floating-point results. [ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md) enforces three strict rules:

1. **Fixed floating-point summation order**: in S2 (`filter_9x9`), threads process disjoint rows, accumulating the exact same weights in `(ky, kx)` order.
2. **Ordered reductions**: in S3 (`vote`), `vote_for_point` runs in parallel over `0..n`, then votes and seeds are aggregated sequentially in ascending point-ID order.
3. **Isolated PRNG stream**: S4–S6 consume a single local `Pcg32` instance per image sequentially. S7 identification is then read-only and parallelized safely across prepared candidates.

Result: outputs from `-j 1`, `-j 4`, `-j 0`, and batch mode are **bit-for-bit identical**.

---

## 4. Memory Budget (`4 B/px` Grid & 24 MP Sizing)

On a `6016×4000` (24 MP) photo, naive copies would easily consume gigabytes per image. `cctag-core` keeps RAM tight via:

- **Compact `EdgePointCollection::grid`**: stores `u32` indices with `u32::MAX` sentinel (**`4 B/px`**, saving `96 MB` at level 0 compared to 64-bit indices/pointers).
- **Zero full-map clones** in `pipeline.rs` (`-640 MB` avoided).
- **Early drops**: intermediate edge maps, gradients, pyramid layers, and level-0 grids are explicitly dropped as soon as S5/S6 finish.
- **Chunked batch concurrency**: `max_concurrent_images` (default `2`) caps the number of decoded high-resolution images in flight at once (`~760 MiB` peak RSS for 1× 24 MP, `~2.45 GiB` for batch concurrency `2`).

---

## 5. Workspace & Companion Crates

| Path | Role | In Root Workspace | Notable Dependencies |
| :--- | :--- | :---: | :--- |
| `crates/cctag-core` | Core library (types, params, bank, generator, PDF, overlay, S1–S7 pipeline) | Yes | `image`, `nalgebra`, `thiserror`, optional `rayon`, `serde`, `pdf-writer` |
| `crates/cctag-cli` | `cctag` binary (single/batch detection, exports, debug diagnostics, target generator, completions) | Yes | `cctag-core`, `clap`, `clap_complete`, `csv`, `indicatif`, `rayon`, `serde_json`, `walkdir` |
| `crates/cctag-py` | Python bindings (`cctag-rs` / `import cctag`, PyO3 + `rust-numpy`, `abi3-py39`) | Standalone | `cctag-core`, `pyo3`, `numpy`, `image` |
| `crates/cctag-c` | C ABI bindings (`cdylib`, `staticlib`, `rlib`, `include/cctag.h`) | Standalone | `cctag-core` (optional `parallel`) |
| `crates/cctag-wasm` | WebAssembly bindings (`wasm-bindgen`, no `rayon`) | Standalone | `cctag-core`, `serde_json`, `wasm-bindgen` |
| `web/` | Browser demo powered by `cctag-wasm` | — | Vanilla JS / HTML / CSS |
| `fuzz/` | `cargo-fuzz` targets (`detect_raw`, `params_json`) | Standalone | `libfuzzer-sys`, `cctag-core` |

### Validation Summary

- **S1–S3 parity** (`fixtures/golden/01.png` & `02.png`): `1.0000` against the `alicevision/CCTag` oracle.
- **S7 detection**: `11/11` reliable markers (`prec=1.0000`, `rec=1.0000`, max center delta `0.35–0.38 px` including the intentional ADR-0035 level-0 origin fix).
- **Synthetic `8×8` ground truth**: center error `0.021–0.131 px`.
- Full details: [Algorithm Internals](algorithm-internals.md) and [Oracle Validation](oracle-validation.md).

---

## 6. Architecture Decision Records (All 39 ADRs)

Every major design trade-off from workspace layout and MSRV to exact Canny parity, `Pcg32`, pixel origin, Rayon determinism, Python bindings, and validation fixes is recorded in the **39 ADRs** on GitHub:

- **[docs/adr/README.md — Full Index of ADRs 0001–0039](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/README.md)**
- Highlights:
  - [ADR-0004](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0004-configuration-explicite.md) — Explicit `Params` (no mutable global singletons)
  - [ADR-0014](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0014-canny-exact.md) — Exact `9×9` Canny kernels
  - [ADR-0030](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0030-conique-normalisee.md) — Full conic normalization in `Ellipse::from_conic`
  - [ADR-0031](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0031-fitzgibbon-et-pcg32.md) — Direct Fitzgibbon fitting & local `Pcg32`
  - [ADR-0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md) — 0-based `DetectedMarker::id` convention
  - [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md) — Consistent level-0 pixel origin
  - [ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md) — Deterministic Rayon CPU parallelism & 24 MP RAM budget
  - [ADR-0038](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0038-binding-python-pyo3.md) — Python `PyO3` / `rust-numpy` (`abi3`) bindings
  - [ADR-0039](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0039-correctifs-parite-algorithme-et-validation.md) — S2–S7 algorithmic parity & validation hardening

---

## 7. Fuzzing Harness (`fuzz/`)

A standalone `cargo-fuzz` harness (excluded from the root workspace) lives in [`fuzz/`](https://github.com/Norman-Francois/cctag-rs/tree/master/fuzz) to verify that `cctag-core` never panics on untrusted buffers or JSON configs:

- **`detect_raw`**: fuzzes `color_buffer_to_gray` and `detect_raw_gray` (bounded `<= 256×256`, varied strides, channel counts, RGB/BGR orders, crown counts).
- **`params_json`**: fuzzes `serde_json::from_slice::<Params>(data)` followed by `Params::validate()`.

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run detect_raw -- -max_total_time=60
cargo +nightly fuzz run params_json -- -max_total_time=60
```
