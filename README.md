# CCTag Rust

**100% pure-Rust**, deterministic, and parallelized port of [alicevision/CCTag](https://github.com/alicevision/CCTag) — concentric circular fiducial marker detector and identifier for photogrammetry, robotics, and metrology (Calvet et al., CVPR 2016).

## Why CCTag Rust?

- **Zero C++ native dependencies**: no OpenCV, Eigen, Boost, or CUDA required at build time or runtime.
- **Verified algorithmic fidelity**: full S1–S7 pipeline validated step-by-step against `alicevision/CCTag` (`76f79a21`), plus a consistent level-0 pixel origin fix ([ADR-0035](docs/adr/0035-origine-pixel-coherente-l0.md)).
- **Bit-for-bit determinism**: identical results across sequential (`-j 1`), multi-threaded (`-j 4`, `-j 0`), and batch (`detect_batch`) runs.
- **Fast and memory-bounded**: processes a 24 MP DSLR photo in **~2.1 s** (`3.37×` speedup on 12 threads) and a 20-photo 24 MP batch in **29 s** with peak RSS capped at **~2.45 GiB** ([ADR-0036](docs/adr/0036-parallelisme-cpu-rayon.md)).
- **Ready for every workflow**: standalone CLI binary for photogrammetry folders, flat-API Rust crate `cctag-core`, and Python bindings `cctag-rs` (`PyO3` + NumPy, native OpenCV `BGR`, GIL released).

---

## Quick Start

### 1. CLI (`cctag`)

Install from prebuilt GitHub Releases, or build from source (Rust 1.88+):

```bash
cargo install --path crates/cctag-cli
# Or build locally:
cargo build --release -p cctag-cli
# Binary: ./target/release/cctag
```

Run detection or generate printable targets:

```bash
# Single image + annotated color overlay
cctag -i fixtures/golden/01.png --overlay /tmp/overlay.png --stats

# Photogrammetry folder (bounded RAM, all cores, CSV file output)
cctag -i /path/to/photos -j 0 --max-concurrent-images 2 --csv -o results.csv

# Low-contrast preset or custom JSON Params file
cctag -i photo.jpg --preset low-contrast --json
cctag -i photo.jpg --config params.json --json

# Generate all 32 printable 3-crown SVG targets (50 mm outer radius)
cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./targets
```

### 2. Rust Library (`cctag-core`)

```toml
# Cargo.toml
[dependencies]
cctag-core = "0.1"
image = "0.25"
```

```rust
use cctag_core::{detect, DetectionStatus, Params};

fn main() -> cctag_core::Result<()> {
    let img = image::open("fixtures/golden/01.png")
        .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
        .to_luma8();

    let params = Params::default(); // 3 crowns, auto threads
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

*(Single-threaded build without `rayon`: `cargo check -p cctag-core --no-default-features`.)*

### 3. Python (`cctag-rs` / NumPy / OpenCV)

```bash
pip install cctag-rs
```

Or build locally from source with `maturin`:

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install maturin numpy
maturin develop -m crates/cctag-py/Cargo.toml --release
```

```python
import cctag

markers = cctag.detect("fixtures/golden/01.png", reliable_only=True)
# Or directly from OpenCV (native BGR without Python-side channel copy):
# markers = cctag.detect(frame_bgr, color_order="bgr", reliable_only=True)
print(markers.centers())
```

---

## Verified Accuracy and Performance

### Accuracy & Fidelity

| Validation Set | Result | Precision / Observed Deviation |
| :--- | :---: | :--- |
| Official fixtures `01.png` & `02.png` (`1920×1440`, 11 markers) | **11/11** (`prec=1.0000`, `rec=1.0000`) | S1/S2/S3 = `1.0000`, max `0.35 px` (`01.png`) / `0.38 px` (`02.png`, incl. intentional ADR-0035 `L=0` offset) |
| `8×8` oversampled synthetic targets (exact ground truth) | **3/3** (`L=0` & multi-level) | Center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center circle) |
| Real DSLR corpus `avant` + `apres` (`46` photos `6016×4000`, `269` targets) | **`268/269`** (`prec=1.0000`, `rec=0.9963`) | Median error `0.034 px` at equal pyramid level (`0.078 px` overall) vs C++ oracle |

### Speed & Memory Footprint (24 MP DSLR `6016×4000`, 12-thread CPU)

| Scenario | Wall Time | Peak RAM (RSS) |
| :--- | :---: | :---: |
| `DSC_0368.JPG` — sequential (`-j 1`, JPEG decode incl.) | `7063.7 ms` | `759.0 MiB` |
| `DSC_0368.JPG` — 4 threads (`-j 4`, JPEG decode incl.) | `2725.4 ms` (`2.59×`) | `737.3 MiB` |
| `DSC_0368.JPG` — auto 12 threads (`-j 0`, JPEG decode incl.) | **`2095.3 ms` (`3.37×`)** | **`759.5 MiB`** |
| 20-photo batch (`-j 0 --max-concurrent-images 2`) | **`29.02 s`** (`~1.45 s/image`, `~5×`) | **`2505.5 MiB`** (`~2.45 GiB`) |

---

## Documentation (Detailed Guides in French)

| Document | Audience | Contents |
| :--- | :--- | :--- |
| [User & CLI Guide](docs/GUIDE_UTILISATEUR.md) | Operators, photogrammetry users | 3/4-crown markers, field capture tips, CLI options, RAM/CPU sizing, troubleshooting |
| [Rust API Guide](docs/GUIDE_API_RUST.md) | Rust developers | `cctag-core` integration, `detect`, `detect_batch`, raw RGB/BGR buffers, custom banks, geometry, generator, overlay |
| [Python API Guide](docs/GUIDE_API_PYTHON.md) | Python / Data / OpenCV developers | `maturin` setup, NumPy/OpenCV `BGR`/PIL inputs, `Params` presets, `DetectionResult` (CSV/JSON/Pandas/Polars), GIL & batch, `mypy --strict` |
| [Parameter Reference](docs/REFERENCE_PARAMETRES.md) | Advanced users, integrators | All 33 `Params` fields, heuristic thresholds, validation rules, ready-to-use profiles |
| [Algorithm & Internals](docs/ALGORITHME_ET_TECHNIQUE.md) | Researchers, contributors | S1–S7 mathematical pipeline, equations, geometric conventions, Rayon determinism, 24 MP memory management |
| [DAT](docs/DAT.md) & [ADRs](docs/adr/README.md) | Architects | Technical Architecture Document and 38 Architecture Decision Records |
| [Oracle & Validation](docs/ORACLE.md) | Maintainers | Step-by-step comparison protocol against `alicevision/CCTag` (`scripts/compare_stages.py`, `scripts/compare.py`) |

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

Contributions are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under **MPL-2.0** ([LICENSE](LICENSE)), matching the upstream `alicevision/CCTag` project.
