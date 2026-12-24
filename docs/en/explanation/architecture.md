# Architecture & Design

This conceptual overview explains how `cctag-rs` is organized across its five interfaces, why outputs are **bit-for-bit deterministic** across thread counts, and how memory stays bounded on 24+ MP images.

For stage-by-stage equations and C++ parity details, see **[Algorithm Internals (S1–S7)](algorithm-internals.md)**.

---

## 1. High-Level Pipeline Overview

```mermaid
flowchart LR
    IMG["Grayscale Image (u8)"] --> S1["S1: Pyramid"]
    S1 -->|"coarse → fine"| S2["S2: 9×9 Canny & Thinning"]
    S2 --> S3["S3: Field-Line Voting"]
    S3 --> S4["S4: Linking, LMeDs & Fitzgibbon"]
    S4 --> S5["S5: Ring Assembly & Validation"]
    S5 -->|"drop maps & pyramid"| S6["S6: Level-0 Reprojection"]
    S6 -->|"drop level0"| S7["S7: Radial Cuts & Orazio ID"]
    S7 --> OUT["Vec<DetectedMarker> (0-based IDs)"]
```

Each stage consumes the minimal state it needs and drops large intermediate buffers immediately before moving forward.

---

## 2. Key Engineering Properties

### Unified Level-0 Pixel Origin (ADR-0035)
Upstream `alicevision/CCTag` applies a legacy `+0.5 px` shift to markers detected at full resolution (`L = 0`), while coarser detections reprojected in S6 use OpenCV's pixel-center convention (`+0.0 px`). [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md) removes that inconsistency so every pyramid layer shares one unified coordinate frame (`(0, 0)` = center of the top-left pixel), achieving `0.021–0.131 px` error on synthetic ground truth.

### Bit-for-Bit Rayon Determinism (ADR-0036)
Parallelism never changes floating-point results:
1. **Fixed summation order** in S2 (`gradients_separable_9x9` uses a deterministic strip-based rank-1 separable `9×9` DoG filter per [ADR-0040](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0040-filtre-dog-separable-f32.md)).
2. **Ordered reductions** in S3 (parallel per-point voting followed by sequential aggregation in ascending `EdgeId` order).
3. **Isolated PRNG stream** per image (`Pcg32` consumed sequentially in S4–S6; S7 identification is purely read-only and parallelized safely).

Result: `-j 1`, `-j 4`, `-j 0`, and batch execution produce **bit-for-bit identical** outputs.

### Bounded Memory Budget on 24+ MP Images
- Compact `EdgePointCollection::grid` storing `u32` indices (`4 B/px`, saving `96 MB` at level 0 vs. 64-bit pointers).
- Zero full-map clones in `pipeline.rs` (`-640 MB` avoided).
- Explicit early drops of edge maps, gradients, pyramid layers, and level-0 grids.
- Chunked batch concurrency capped by `Params::max_concurrent_images` (`~760 MiB` peak RSS at concurrency `1`, `~2.45 GiB` at default `2`, *pre-ADR-0040..0042 baseline*).
- Explicit `[profile.release]` tuning (`lto = "thin"`, `codegen-units = 1` for native crates; `lto = true` for `cctag-wasm`) per [ADR-0042](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0042-profil-release-lto.md).

---

## 3. Repository & Crate Architecture

| Path | Role | In Root Workspace | Notable Dependencies |
| :--- | :--- | :---: | :--- |
| `crates/cctag-core` | Pure-Rust core library (`#![forbid(unsafe_code)]`, S1–S7, bank, generator, PDF, overlay) | Yes | `image`, `nalgebra`, `thiserror`, optional `rayon`, `serde`, `pdf-writer` |
| `crates/cctag-cli` | `cctag` binary (detect, generate, init-config, completions, exports) | Yes | `cctag-core`, `clap`, `clap_complete`, `csv`, `indicatif`, `rayon`, `serde_json`, `walkdir` |
| `crates/cctag-py` | Python bindings (`cctag-rs` / `import cctag`, PyO3 + `rust-numpy`, `abi3-py39`) | Standalone | `cctag-core`, `pyo3`, `numpy`, `image` |
| `crates/cctag-c` | C ABI bindings (`cdylib`, `staticlib`, `rlib`, `include/cctag.h`) | Standalone | `cctag-core` (optional `parallel`) |
| `crates/cctag-wasm` | WebAssembly bindings (`wasm-bindgen`, no `rayon`) | Standalone | `cctag-core`, `serde_json`, `wasm-bindgen` |
| `web/` | Interactive browser demo powered by `cctag-wasm` | — | Vanilla JS / HTML / CSS |
| `fuzz/` | `cargo-fuzz` targets (`detect_raw`, `params_json`) | Standalone | `libfuzzer-sys`, `cctag-core` |

---

## 4. Fuzzing Harness (`fuzz/`)

A standalone `cargo-fuzz` harness (excluded from the root workspace) verifies that `cctag-core` never panics on untrusted buffers or JSON configs:

- **`detect_raw`**: fuzzes `color_buffer_to_gray` and `detect_raw_gray` (bounded `<= 256×256`, varied strides, channel counts, RGB/BGR orders, crown counts).
- **`params_json`**: fuzzes `serde_json::from_slice::<Params>(data)` followed by `Params::validate()`.

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run detect_raw -- -max_total_time=60
cargo +nightly fuzz run params_json -- -max_total_time=60
```

---

## Further Reading

- **[Algorithm Internals (S1–S7)](algorithm-internals.md)** — exact math and C++ parity per stage.
- **[Oracle Validation](oracle-validation.md)** — comparison protocol against `alicevision/CCTag`.
- **[Design Decisions (ADRs)](design-decisions.md)** — thematic index of all **42** ADRs (including release LTO per ADR-0042 and lock-step S7 search per ADR-0041).
- **[Known Limitations](limitations.md)** — operational limits and non-goals.
