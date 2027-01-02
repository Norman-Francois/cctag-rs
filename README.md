# cctag-rs

[![CI](https://github.com/Norman-Francois/cctag-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/Norman-Francois/cctag-rs/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/cctag-core.svg)](https://crates.io/crates/cctag-core)
[![docs.rs](https://docs.rs/cctag-core/badge.svg)](https://docs.rs/cctag-core)
[![PyPI](https://img.shields.io/pypi/v/cctag-rs.svg)](https://pypi.org/project/cctag-rs/)
[![License: MPL-2.0](https://img.shields.io/badge/License-MPL--2.0-blue.svg)](https://github.com/Norman-Francois/cctag-rs/blob/master/LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.90%2B-orange.svg)](https://www.rust-lang.org)
[![Python](https://img.shields.io/badge/Python-3.9%2B-blue.svg)](https://www.python.org)

**`cctag-rs`** is an **unofficial, independent, 100% pure-Rust**, deterministic, and parallelized implementation of [alicevision/CCTag](https://github.com/alicevision/CCTag) — a concentric circular fiducial marker detector and identifier designed for **photogrammetry, robotics, camera calibration, and metrology** (Calvet et al., CVPR 2016).

**[Documentation](https://norman-francois.github.io/cctag-rs/)** · **[Python API Reference](https://norman-francois.github.io/cctag-rs/reference/python-api/)** · **[Rust API (`docs.rs`)](https://docs.rs/cctag-core)** · **[Live WASM Demo](https://norman-francois.github.io/cctag-rs/demo/)** · **[Quickstart Notebook](https://github.com/Norman-Francois/cctag-rs/blob/master/examples/quickstart.ipynb)**

<table>
  <tr>
    <td align="center" width="56%">
      <img src="https://raw.githubusercontent.com/Norman-Francois/cctag-rs/master/docs/assets/overlay_01.png" alt="cctag-rs detection overlay on fixtures/golden/01.png showing 5 reliable 3-crown markers (IDs 0, 15, 16, 19, 20)" width="100%" />
    </td>
    <td align="center" width="22%">
      <img src="https://raw.githubusercontent.com/Norman-Francois/cctag-rs/master/docs/assets/marker_3crowns_id0.svg" alt="Printable 3-crown CCTag marker #0 (SVG)" width="100%" />
    </td>
    <td align="center" width="22%">
      <img src="https://raw.githubusercontent.com/Norman-Francois/cctag-rs/master/docs/assets/marker_4crowns_id0.svg" alt="Printable 4-crown CCTag marker #0 (SVG)" width="100%" />
    </td>
  </tr>
  <tr>
    <td align="center"><sub><strong>Overlay on <code>fixtures/golden/01.png</code></strong> — 5/5 reliable markers detected (including edge-clipped <code>#16</code>)</sub></td>
    <td align="center"><sub><strong>3-crown marker <code>#0</code></strong><br />32 IDs (<code>0..=31</code>)</sub></td>
    <td align="center"><sub><strong>4-crown marker <code>#0</code></strong><br />128 IDs (<code>0..=127</code>)</sub></td>
  </tr>
</table>

---

## Why `cctag-rs`?

Square binary markers such as AprilTag and ArUco are great general-purpose fiducials when images are sharp and dictionary size matters most. **CCTag** uses concentric circular crowns with a photometric signature — it was specifically engineered for **severe motion blur, defocus, and extreme oblique perspective**, where square corners disappear first.

`cctag-rs` brings the full S1–S7 CCTag algorithm to Rust, Python, and the command line **without any C++ toolchain or native dependencies**:

| Property | `cctag-rs` (Rust / Python / CLI) | `alicevision/CCTag` (C++) | AprilTag | ArUco (OpenCV) |
| :--- | :--- | :--- | :--- | :--- |
| **Installation** | `cargo` / `pip` / prebuilt binary | CMake build or vcpkg | C/Python bindings or `apriltag-rs` | Bundled with OpenCV |
| **Native dependencies** | **None** (100% pure Rust) | Boost, Eigen, OpenCV *(opt. CUDA)* | None / C compiler | OpenCV |
| **Motion blur & defocus** | **Very high** (concentric voting) | **Very high** (concentric voting) | Moderate (corner-based) | Moderate (corner-based) |
| **Strong perspective** | **Very high** (up to `a/b ≤ 8.0`) | **Very high** (up to `a/b ≤ 8.0`) | Good | Good |
| **Sub-pixel center accuracy** | **`0.02–0.13 px`** synthetic (`0.092 px` sweep median), `0.195 px` median vs oracle | High (level-0 `+0.5 px` bias: `0.227 px` sweep median) | High (quad corners) | Moderate–High |
| **Determinism** | **Bit-for-bit** across `-j 1`, `-j N`, batch | Thread/CUDA-dependent in places | Typically deterministic | Typically deterministic |
| **License** | **MPL-2.0** | **MPL-2.0** | BSD-2-Clause | Apache-2.0 |

### Highlights

- **Zero C++ dependencies**: no OpenCV, Eigen, Boost, or CUDA at compile time or runtime.
- **Verified algorithmic fidelity**: full S1–S7 pipeline validated against `alicevision/CCTag`, with a consistent level-0 pixel origin fix ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)).
- **Bit-for-bit determinism**: identical output across sequential (`-j 1`), multi-threaded (`-j N`, `-j 0`), and batch runs.
- **Memory-bounded batch processing**: compact `4 B/px` edge grid and chunked concurrency (`max_concurrent_images`) keep peak RAM bounded even on 24+ MP images ([ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md)).
- **Five ready-to-use interfaces**:
  - **`cctag`** CLI binary — single/batch detection, JSON/CSV/Metashape/Meshroom/COLMAP exports, debug diagnostics, visual overlays, SVG/PNG/PDF target generator
  - **`cctag-core`** Rust crate — flat FFI-friendly API with optional `parallel`, `serde`, `image-io`, `pdf`, `overlay`, and `internals` features
  - **`cctag-rs`** Python package — `PyO3` + NumPy (`abi3-py39`), native OpenCV `BGR` support, `bytes`/`BytesIO`, streaming batches, GIL released
  - **`cctag-c`** C / C++ ABI — `cdylib`/`staticlib`/`rlib` with reusable `CctagDetector`, `CctagParams`, presets, and strided RGB/BGR entry points
  - **`cctag-wasm`** WebAssembly package — client-side browser detection, overlays, and SVG generation powering the [live demo](https://norman-francois.github.io/cctag-rs/demo/)

---

## Understanding 3-Crown vs 4-Crown Markers

A CCTag consists of **`N` concentric alternating black-and-white crowns** (`2N` elliptical boundary curves) surrounding a white inner disk. Each marker encodes its ID in the **radii ratios** between the crowns rather than in a binary grid.

| Marker Family | Flag / Param | Boundary Ellipses (`2N`) | Valid IDs (`0`-based) | When to Choose It |
| :--- | :---: | :---: | :---: | :--- |
| **3 crowns** | `-n 3` *(default)* | 6 | **`0..=31`** (32 IDs) | **Default choice.** Best robustness to distance, blur, and small apparent size (`40–200 px` outer diameter recommended). |
| **4 crowns** | `-n 4` | 8 | **`0..=127`** (128 IDs) | Large sites needing more than 32 unique targets. Allow **~30–40% more pixels in diameter** so inner crowns stay resolved after Canny smoothing. |

> [!TIP]
> **ID convention (`0`-based):** the CLI, Python package, and `cctag_core::detect` all return `0`-based IDs (`0..=31` / `0..=127`), matching `alicevision/CCTag`'s `./detection` binary and printable targets (`0000`–`0031`). Only the low-level ratio matcher `MarkerBank::identify()` uses `1`-based IDs for upstream compatibility.

---

## Scope & Current Limitations

To keep expectations clear:

- **CPU-only**: multi-threaded via `rayon`, with no GPU/CUDA backend planned for `v0.1`.
- **2D detection & geometry only**: `cctag-rs` does **not** include built-in 6-DoF pose estimation (PnP). It outputs sub-pixel centers, outer/inner ellipse geometry, quality scores, and IDs ready to feed into your own calibration, bundle adjustment, or PnP solver.

---

## Try It in 30 Seconds

Generate a printable PNG target and immediately detect it — no external sample image required:

```bash
# 1. Generate a 512×512 oversampled 3-crown marker (ID 0)
cctag generate --n-crowns 3 --ids 0 --format png --size-px 512 --out ./demo

# 2. Detect it and print timing stats
cctag -i ./demo/cctag3_0000.png --stats
```

Example output:

```text
Generated 1 marker(s) in ./demo
id=Some(0) status=Reliable center=(255.92, 255.99) quality=3.242
image=1 reliable=1 elapsed_ms=53.7 threads=auto
```

---

## Installation

### CLI (`cctag`)

Download a prebuilt binary from [GitHub Releases](https://github.com/Norman-Francois/cctag-rs/releases), install via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall), or build from source (Rust 1.90+):

```bash
cargo binstall cctag-cli
# Or build from source:
cargo install --path crates/cctag-cli
```

### Python (`cctag-rs`)

> [!NOTE]
> **`v0.1.0` status:** `cctag-rs` is currently in pre-release while PyPI publishing is being finalized. If `pip install cctag-rs` is not yet available in your environment, build the extension from source below.

```bash
pip install cctag-rs
# Optional DataFrame / Pillow extras:
pip install "cctag-rs[pandas,polars,pillow]"
```

<details>
<summary>Build Python bindings from source</summary>

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install maturin numpy
maturin develop -m crates/cctag-py/Cargo.toml --release
```

</details>

### Rust (`cctag-core`)

```toml
[dependencies]
cctag-core = "0.1"
image = "0.25"
```

#### Cargo Feature Flags

| Feature | Default | Description |
| :--- | :---: | :--- |
| `parallel` | Yes | Multi-threaded intra-image and batch detection via `rayon`. |
| `serde` | Yes | `Serialize` / `Deserialize` implementations for `Params`, `DetectedMarker`, and geometry types. |
| `image-io` | Yes | Enables file decoding (`png`, `jpeg`, `tiff`, `bmp`) and `detect_file`. |
| `pdf` | Yes | Pure-Rust multi-page vector PDF 1.4 marker sheet generator via `pdf-writer`. |
| `overlay` | No | Annotated RGB overlay rendering (`cctag_core::overlay`). |
| `internals` | No | Exposes internal modules (`imaging`, `detection`, `identify`) for inspection and oracle tools. |

For a minimal single-threaded core with no image codecs or `serde`, use:

```toml
[dependencies]
cctag-core = { version = "0.1", default-features = false }
```

---

## Quick Start

### CLI

```bash
# Single image with annotated color overlay and timing stats
cctag -i fixtures/golden/01.png --overlay /tmp/overlay.png --stats

# Recursive batch on a folder with bounded RAM and CSV output
cctag -i /path/to/images --recursive -j 0 --max-concurrent-images 2 --csv -o results.csv

# Use a built-in preset or custom JSON Params file
cctag -i photo.jpg --preset low-contrast --json
cctag -i photo.jpg --config params.json --json

# Generate all 32 printable 3-crown SVG targets (50 mm outer radius)
cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./targets
```

### Python

Note: the PyPI package name is **`cctag-rs`**, and the imported Python module is **`cctag`**.

```python
import cctag

# From an image path (PNG, JPEG, TIFF, BMP)
markers = cctag.detect("fixtures/golden/01.png", reliable_only=True)
print(markers.centers())  # np.ndarray (N, 2) float32

# Directly from OpenCV (native BGR without Python-side channel copy)
# import cv2
# frame_bgr = cv2.imread("photo.jpg")
# markers = cctag.detect(frame_bgr, color_order="bgr", crowns=3, threads=4)
```

### Rust

```rust
use cctag_core::{detect, DetectionStatus, Params};

fn main() -> cctag_core::Result<()> {
    let img = image::open("fixtures/golden/01.png")
        .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
        .to_luma8();

    let params = Params::default();
    for marker in detect(&img, &params)? {
        if marker.status == DetectionStatus::Reliable {
            println!(
                "ID {:?} at ({:.2}, {:.2}) | quality={:.3}",
                marker.id, marker.center.x, marker.center.y, marker.quality
            );
        }
    }
    Ok(())
}
```

---

## Validation & Performance

### Accuracy (Reproducible Test Suite)

| Benchmark | Result | Notes |
| :--- | :---: | :--- |
| Official fixtures `01.png` & `02.png` (`1920×1440`, 11 markers) | **11/11** (`prec=1.0000`, `rec=1.0000`) | **`5.06×`** vs C++ (`159.8` vs `808.3 ms`), median Δ `0.195 px` (edge `#16` C++ TBB jitter `0.04–1.27 px`) |
| Synthetic 3-crown sweeps (`66` images, `264` GT) | **209/264** (`0 FP`, `100.0%` prec.) vs C++ `211/264` (`1 FP`) | **`10.00×`** vs C++ (`1.82` vs `18.21 s`), GT median **`0.0920 px`** vs `0.2266 px` C++ (`66.1` vs `135.4 MB` RSS) |
| `8×8` oversampled synthetic targets (exact ground truth) | **3/3** (`L=0` & multi-level) | Center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center circle) |

To reproduce these comparisons on your own photos or synthetic stress sweeps (locally or via Docker), see the **[Benchmarking Guide](https://norman-francois.github.io/cctag-rs/guides/benchmarking/)**.

### Optimization Speedups (ADR-0040..0042, `cctag --release`, median of 3 runs)

| Fixture (`1920×1440`) | `-j 1` (sequential) | `-j 0` (auto threads) | Output Delta |
| :--- | :---: | :---: | :---: |
| `fixtures/golden/01.png` | `641.4 → 252.6 ms` (**2.54×**, `-60.6%`) | `178.5 → 109.5 ms` (**1.63×**, `-38.7%`) | `0.000000 px` (byte-identical JSON) |
| `fixtures/golden/02.png` | `660.1 → 268.1 ms` (**2.46×**, `-59.4%`) | `182.7 → 122.7 ms` (**1.49×**, `-32.8%`) | `0.000000 px` (byte-identical JSON) |

### Scaling (24 MP `6016×4000`, 12-thread CPU — *pre-ADR-0040..0042 baseline*)

| Mode | Throughput / Wall Time | Peak RAM (RSS) |
| :--- | :---: | :---: |
| Single 24 MP image — sequential (`-j 1`) | `~7.06 s` | `~759 MiB` |
| Single 24 MP image — 4 threads (`-j 4`) | `~2.73 s` (`2.59×`) | `~737 MiB` |
| Single 24 MP image — auto 12 threads (`-j 0`) | **`~2.10 s` (`3.37×`)** | **`~760 MiB`** |
| Batch 24 MP (`-j 0 --max-concurrent-images 2`) | **`~1.45 s/image` (`~5×`)** | **`~2.45 GiB`** |

---

## Where to Start?

Pick your profile to jump straight to the right page:

| Profile | Best Starting Point |
| :--- | :--- |
| **New user / field technician** | [Live WASM Demo](https://norman-francois.github.io/cctag-rs/demo/) (zero install) · [Getting Started](https://norman-francois.github.io/cctag-rs/tutorials/getting-started/) · [First Survey Tutorial](https://norman-francois.github.io/cctag-rs/tutorials/first-survey/) · [Glossary](https://norman-francois.github.io/cctag-rs/reference/glossary/) |
| **CLI & photogrammetry** | [CLI Guide](https://norman-francois.github.io/cctag-rs/guides/cli/) · [Photogrammetry Workflows](https://norman-francois.github.io/cctag-rs/guides/photogrammetry-workflows/) · [Troubleshooting & FAQ](https://norman-francois.github.io/cctag-rs/guides/troubleshooting/) |
| **Python / OpenCV / Data Science** | [Python & OpenCV Tutorial](https://norman-francois.github.io/cctag-rs/tutorials/python-opencv/) · [Python Guide](https://norman-francois.github.io/cctag-rs/guides/python/) · [Python API Reference](https://norman-francois.github.io/cctag-rs/reference/python-api/) |
| **Rust developer** | [Rust Quickstart](https://norman-francois.github.io/cctag-rs/tutorials/rust-quickstart/) · [Rust Guide](https://norman-francois.github.io/cctag-rs/guides/rust/) · [Rust API (`docs.rs`)](https://docs.rs/cctag-core) |
| **C / C++ or WebAssembly** | [C / C++ API Reference](https://norman-francois.github.io/cctag-rs/reference/c-api/) · [WebAssembly API Reference](https://norman-francois.github.io/cctag-rs/reference/wasm-api/) · [Compatibility](https://norman-francois.github.io/cctag-rs/reference/compatibility/) |
| **Researcher / contributor** | [Architecture](https://norman-francois.github.io/cctag-rs/explanation/architecture/) · [Algorithm Internals](https://norman-francois.github.io/cctag-rs/explanation/algorithm-internals/) · [ADRs (0001–0042)](https://norman-francois.github.io/cctag-rs/explanation/design-decisions/) |

---

## Documentation

Documentation follows the [Diátaxis](https://diataxis.fr/) structure and uses the native format of each ecosystem:

- **Unified Portal (GitHub Pages):** **[norman-francois.github.io/cctag-rs](https://norman-francois.github.io/cctag-rs/)** — tutorials, guides, CLI, C, WASM, auto-generated **Python API reference** (`mkdocstrings`), parameters, compatibility, glossary, architecture, and the live WASM demo (`/demo/`).
- **Native Rust API (`docs.rs`):** **[docs.rs/cctag-core](https://docs.rs/cctag-core)** — canonical `rustdoc` with searchable signatures, feature flags, and doc-tests.
- **Repository map:** [`docs/README.md`](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/README.md) explains the source layout and local build commands (`just docs`).

| Section | Pages |
| :--- | :--- |
| **Tutorials** | [Getting Started](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/tutorials/getting-started.md) · [First Photogrammetry Survey](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/tutorials/first-survey.md) · [Python & OpenCV Quickstart](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/tutorials/python-opencv.md) · [Rust Quickstart](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/tutorials/rust-quickstart.md) |
| **How-to Guides** | [Cookbook (10 Recipes)](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/cookbook.md) · [Photogrammetry Workflows](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/photogrammetry-workflows.md) · [Benchmarking](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/benchmarking.md) · [Troubleshooting & FAQ](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/troubleshooting.md) · [CLI Guide](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/cli.md) · [Python Guide](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/python.md) · [Rust Guide](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/guides/rust.md) |
| **Reference** | [Python API Reference](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/python-api.md) · [Rust API (`docs.rs`)](https://docs.rs/cctag-core) · [Parameters (33 fields)](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/parameters.md) · [C / C++ API](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/c-api.md) · [WebAssembly API](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/wasm-api.md) · [Compatibility & Stability](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/compatibility.md) · [Glossary](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/reference/glossary.md) |
| **Explanation** | [Architecture & Design](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/explanation/architecture.md) · [Algorithm Internals (S1–S7)](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/explanation/algorithm-internals.md) · [Oracle Validation](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/explanation/oracle-validation.md) · [Design Decisions (42 ADRs)](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/explanation/design-decisions.md) · [Known Limitations](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/en/explanation/limitations.md) |

---

## Repository Structure

```text
crates/cctag-core/       Pure-Rust library (S1–S7 detection, marker bank, generator, PDF, overlay, batch)
crates/cctag-cli/        `cctag` CLI binary (detect, generate, init-config, completions, exports)
crates/cctag-py/         `cctag-rs` Python bindings (PyO3 + rust-numpy, abi3, PEP 561 stubs)
crates/cctag-c/          C ABI (`cdylib`/`staticlib`/`rlib`, `cctag.h`) — standalone crate
crates/cctag-wasm/       WebAssembly bindings (`wasm-bindgen`) — standalone crate
web/                     Browser demo powered by `cctag-wasm`
examples/                Interactive quickstart Jupyter notebook (`quickstart.ipynb`)
fuzz/                    Standalone `cargo-fuzz` harness (`detect_raw`, `params_json`)
docker/                  Optional C++ oracle + Rust benchmark container (`Dockerfile.benchmark`, `cctag_cpp_oracle.cpp`)
docs/                    Guides, parameter reference, ADRs, oracle protocol, visual assets
fixtures/                Test images and official CCTag golden fixtures
scripts/                 Version/doc sync, oracle comparisons, and `scripts/bench/` A/B benchmark suite
```

---

## Academic Citation

If you use `cctag-rs` in research, please cite the original CCTag paper alongside this implementation:

```bibtex
@inproceedings{Calvet_2016_CVPR,
  author    = {Calvet, Lilian and Gurdjos, Pierre and Griwodz, Carsten and Gasparini, Simone},
  title     = {Detection and Accurate Localization of Circular Fiducials Under Highly Challenging Conditions},
  booktitle = {Proceedings of the IEEE Conference on Computer Vision and Pattern Recognition (CVPR)},
  month     = {June},
  year      = {2016},
  pages     = {562-570}
}

@software{cctag_rs,
  title  = {cctag-rs: Pure-Rust Deterministic CCTag Fiducial Marker Detector},
  author = {{CCTag Rust contributors}},
  url    = {https://github.com/Norman-Francois/cctag-rs},
  year   = {2026},
  license = {MPL-2.0}
}
```

---

## Acknowledgments

`cctag-rs` builds directly upon the research and open-source implementation of [alicevision/CCTag](https://github.com/alicevision/CCTag) (MPL-2.0). `cctag-rs` is an independent, unofficial port and is not affiliated with, maintained by, or endorsed by the AliceVision organization. Full third-party attributions for the marker ratio tables, Canny kernels, and official golden test fixtures are documented in [NOTICE](https://github.com/Norman-Francois/cctag-rs/blob/master/NOTICE).

---

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](https://github.com/Norman-Francois/cctag-rs/blob/master/CONTRIBUTING.md), [CODE_OF_CONDUCT.md](https://github.com/Norman-Francois/cctag-rs/blob/master/CODE_OF_CONDUCT.md), [SECURITY.md](https://github.com/Norman-Francois/cctag-rs/blob/master/SECURITY.md), and [CHANGELOG.md](https://github.com/Norman-Francois/cctag-rs/blob/master/CHANGELOG.md).

Licensed under the **Mozilla Public License 2.0** ([LICENSE](https://github.com/Norman-Francois/cctag-rs/blob/master/LICENSE)), matching the upstream `alicevision/CCTag` project.
