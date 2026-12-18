# cctag-rs

[![License: MPL-2.0](https://img.shields.io/badge/License-MPL--2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-1.88%2B-orange.svg)](https://www.rust-lang.org)
[![Python](https://img.shields.io/badge/Python-3.9%2B-blue.svg)](https://www.python.org)

**`cctag-rs`** is a **100% pure-Rust**, deterministic, and parallelized implementation of [alicevision/CCTag](https://github.com/alicevision/CCTag) — a concentric circular fiducial marker detector and identifier for photogrammetry, robotics, and metrology (Calvet et al., CVPR 2016).

---

## Features

- **Zero C++ dependencies**: no OpenCV, Eigen, Boost, or CUDA required at compile time or runtime.
- **Verified algorithmic fidelity**: full S1–S7 pipeline validated against `alicevision/CCTag`, with a consistent level-0 pixel origin fix ([ADR-0035](docs/adr/0035-origine-pixel-coherente-l0.md)).
- **Bit-for-bit determinism**: identical output across sequential (`-j 1`), multi-threaded (`-j N`, `-j 0`), and batch runs.
- **Memory-bounded batch processing**: compact `4 B/px` edge grid and chunked concurrency (`max_concurrent_images`) keep peak RAM bounded even on 24+ MP images ([ADR-0036](docs/adr/0036-parallelisme-cpu-rayon.md)).
- **Three ready-to-use interfaces**:
  - **`cctag`** CLI binary (single/batch detection, JSON/CSV export, visual overlays, SVG/PNG target generator)
  - **`cctag-core`** Rust crate (flat FFI-friendly API, optional `rayon` parallelism and `overlay` rendering)
  - **`cctag-rs`** Python package (`PyO3` + NumPy, `abi3-py39`, native OpenCV `BGR` support, GIL released)

---

## Installation

### CLI (`cctag`)

Download a prebuilt binary from [GitHub Releases](../../releases), or install from source (Rust 1.88+):

```bash
cargo install --path crates/cctag-cli
```

### Python (`cctag-rs`)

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

*(Disable `rayon` for single-threaded builds via `default-features = false`.)*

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
| Official fixtures `01.png` & `02.png` (`1920×1440`, 11 markers) | **11/11** (`prec=1.0000`, `rec=1.0000`) | S1–S3 parity `1.0000`, max `0.35 px` (`01.png`) / `0.38 px` (`02.png`) |
| `8×8` oversampled synthetic targets (exact ground truth) | **3/3** (`L=0` & multi-level) | Center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center circle) |

### Scaling (24 MP `6016×4000`, 12-thread CPU)

| Mode | Throughput / Wall Time | Peak RAM (RSS) |
| :--- | :---: | :---: |
| Single 24 MP image — sequential (`-j 1`) | `~7.06 s` | `~759 MiB` |
| Single 24 MP image — 4 threads (`-j 4`) | `~2.73 s` (`2.59×`) | `~737 MiB` |
| Single 24 MP image — auto 12 threads (`-j 0`) | **`~2.10 s` (`3.37×`)** | **`~760 MiB`** |
| Batch 24 MP (`-j 0 --max-concurrent-images 2`) | **`~1.45 s/image` (`~5×`)** | **`~2.45 GiB`** |

---

## Documentation

Detailed guides (currently in French) are available in [`docs/`](docs/):

| Document | Audience | Contents |
| :--- | :--- | :--- |
| [User & CLI Guide](docs/GUIDE_UTILISATEUR.md) | Operators, photogrammetry users | 3/4-crown targets, field capture tips, CLI options, RAM/CPU sizing |
| [Rust API Guide](docs/GUIDE_API_RUST.md) | Rust developers | `cctag-core` integration, `detect`, `detect_batch`, raw buffers, geometry, overlay |
| [Python API Guide](docs/GUIDE_API_PYTHON.md) | Python / Data / OpenCV developers | `maturin`, NumPy/OpenCV `BGR`/PIL, presets, `DetectionResult`, GIL & batch, `mypy --strict` |
| [Parameter Reference](docs/REFERENCE_PARAMETRES.md) | Advanced users, integrators | All 33 `Params` fields, thresholds, validation rules, profiles |
| [Algorithm & Internals](docs/ALGORITHME_ET_TECHNIQUE.md) | Researchers, contributors | S1–S7 mathematical pipeline, Rayon determinism, memory management |
| [DAT](docs/DAT.md) & [ADRs](docs/adr/README.md) | Architects | Technical Architecture Document and 38 Architecture Decision Records |
| [Oracle & Validation](docs/ORACLE.md) | Maintainers | Step-by-step comparison protocol against `alicevision/CCTag` |

---

## Repository Structure

```text
crates/cctag-core/       Pure-Rust library (S1–S7 detection, marker bank, generator, overlay, batch)
crates/cctag-cli/        `cctag` CLI binary (single/batch detection, JSON/CSV/overlay, generator)
crates/cctag-py/         `cctag-rs` Python bindings (PyO3 + rust-numpy, abi3, PEP 561 stubs)
docs/                    Guides, parameter reference, DAT, ADRs, and oracle protocol
fixtures/                Test images and official CCTag golden fixtures
scripts/                 C++ / Rust oracle comparison scripts
```

## Contributing & License

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).

Licensed under the **Mozilla Public License 2.0** ([LICENSE](LICENSE)), matching the upstream `alicevision/CCTag` project.
