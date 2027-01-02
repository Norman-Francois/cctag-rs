# cctag-rs

**`cctag-rs`** is an **unofficial, independent, 100% pure-Rust**, deterministic, and parallelized implementation of [alicevision/CCTag](https://github.com/alicevision/CCTag) — a concentric circular fiducial marker detector and identifier designed for **photogrammetry, robotics, camera calibration, and metrology** (Calvet et al., CVPR 2016). It is not affiliated with, maintained by, or endorsed by the AliceVision organization.

No OpenCV. No Eigen. No Boost. No CUDA. Just a fast, memory-bounded detector available from the **command line**, **Python**, **Rust**, **C**, and **WebAssembly**.

<div align="center" markdown>
[:material-play-circle: **Try the Live WASM Demo (zero install)**](https://norman-francois.github.io/cctag-rs/demo/){ .md-button .md-button--primary }
[:material-language-python: **Python API Reference**](reference/python-api.md){ .md-button }
[:material-language-rust: **Rust API (`docs.rs`)**](https://docs.rs/cctag-core){ .md-button }
</div>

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
    <td align="center"><sub><strong>Detection overlay on <code>fixtures/golden/01.png</code></strong> — 5/5 reliable markers (including edge-clipped <code>#16</code>)</sub></td>
    <td align="center"><sub><strong>3-crown marker <code>#0</code></strong><br />32 IDs (<code>0..=31</code>)</sub></td>
    <td align="center"><sub><strong>4-crown marker <code>#0</code></strong><br />128 IDs (<code>0..=127</code>)</sub></td>
  </tr>
</table>

---

## Start Here by Role

<div class="grid cards" markdown>

-   🧭 **New User / Field Technician**

    ---

    Install in 1 minute, understand 3 vs. 4 crowns, and print a calibrated A4/Letter/A3 sheet with a 50 mm verification ruler.

    [Getting Started](tutorials/getting-started.md) · [First Survey Tutorial](tutorials/first-survey.md) · [Glossary](reference/glossary.md)

-   📷 **CLI & Photogrammetry**

    ---

    Run bounded-RAM 24 MP batches and export directly to Agisoft Metashape, AliceVision/Meshroom, or COLMAP.

    [CLI Guide](guides/cli.md) · [Photogrammetry Workflows](guides/photogrammetry-workflows.md) · [Cookbook](guides/cookbook.md)

-   🐍 **Python / OpenCV / Data Science**

    ---

    Zero-copy `BGR`, `bytes`/`BytesIO`, streaming batches with `tqdm`, Pandas/Polars DataFrames, `mypy --strict`, and full NumPy-style API docs.

    [Python & OpenCV Tutorial](tutorials/python-opencv.md) · [Python Guide](guides/python.md) · [Python API Reference](reference/python-api.md)

-   ⚙️ **Rust Developer**

    ---

    Reusable `Detector`, `#![forbid(unsafe_code)]`, minimal feature flags, Rayon determinism, and native `docs.rs` documentation.

    [Rust Quickstart](tutorials/rust-quickstart.md) · [Rust Guide](guides/rust.md) · [Rust API (`docs.rs`) ↗](https://docs.rs/cctag-core)

-   🔌 **C / C++ & WebAssembly**

    ---

    Embed `cctag-c` (`cdylib`/`staticlib`, `cctag.h`) in C/C++ hosts or run `cctag-wasm` client-side in the browser.

    [C / C++ API Reference](reference/c-api.md) · [WebAssembly API Reference](reference/wasm-api.md) · [Compatibility](reference/compatibility.md)

-   🔬 **Researcher & Contributor**

    ---

    Explore the S1–S7 pipeline, mathematical parity with `alicevision/CCTag`, benchmarks, oracle validation, and 42 ADRs.

    [Architecture](explanation/architecture.md) · [Algorithm Internals](explanation/algorithm-internals.md) · [Benchmarking](guides/benchmarking.md) · [ADRs](explanation/design-decisions.md)

</div>

---

## Try It in 30 Seconds

Generate a synthetic 3-crown marker and immediately detect it — no sample photos required:

=== "CLI"

    ```bash
    # 1. Generate a 512x512 oversampled 3-crown marker (ID 0)
    cctag generate --n-crowns 3 --ids 0 --format png --size-px 512 --out ./demo

    # 2. Detect it and print timing stats
    cctag detect -i ./demo/cctag3_0000.png --stats
    ```

    ```text
    Generated 1 marker(s) in ./demo
    id=Some(0) status=Reliable center=(255.92, 255.99) quality=3.242
    image=1 reliable=1 elapsed_ms=53.7 threads=auto
    ```

=== "Python"

    ```python
    import cctag

    # 1. Generate a synthetic 3-crown target in memory (NumPy uint8)
    img = cctag.generate(marker_id=0, crowns=3, size=512, margin_ratio=0.15)

    # 2. Detect it and inspect the center coordinates
    markers = cctag.detect(img, crowns=3, reliable_only=True)
    m = markers.by_id(0)
    print(f"ID={m.id} center=({m.x:.2f}, {m.y:.2f}) quality={m.quality:.3f}")
    ```

=== "Rust"

    ```rust
    use cctag_core::{render_marker_gray, Detector, Params};

    fn main() -> cctag_core::Result<()> {
        let img = render_marker_gray(0, 3, 512, 0.15)?;
        let detector = Detector::new(Params::three_crowns())?;
        for m in detector.detect(&img)?.into_iter().filter(|m| m.is_reliable()) {
            println!("ID={:?} center=({:.2}, {:.2}) quality={:.3}", m.id, m.center.x, m.center.y, m.quality);
        }
        Ok(())
    }
    ```

---

## Why `cctag-rs`?

Square binary tags such as **AprilTag** and **ArUco** are great general-purpose fiducials when images are sharp and you need large dictionaries. **CCTag** uses concentric alternating black-and-white circular crowns encoded by their **radii ratios** — it was built specifically for **motion blur, defocus, and extreme oblique perspective**, where square corners disappear first.

| Property | `cctag-rs` (Rust / Python / CLI) | `alicevision/CCTag` (C++) | AprilTag | ArUco (OpenCV) |
| :--- | :--- | :--- | :--- | :--- |
| **Installation** | `cargo`, `pip`, or prebuilt binary | CMake build or vcpkg/conda | C/Python bindings or `apriltag-rs` | Bundled with OpenCV |
| **Native dependencies** | **None** (100% pure Rust) | Boost, Eigen, OpenCV *(opt. CUDA)* | None / C compiler | OpenCV |
| **Motion blur & defocus** | **Very high** (concentric voting) | **Very high** (concentric voting) | Moderate (corner-based) | Moderate (corner-based) |
| **Strong perspective** | **Very high** (up to `a/b ≤ 8.0`) | **Very high** (up to `a/b ≤ 8.0`) | Good | Good |
| **Sub-pixel center accuracy** | **`0.02–0.13 px`** synthetic (`0.092 px` sweep median), `0.195 px` median vs oracle | High (level-0 `+0.5 px` bias: `0.227 px` sweep median) | High (quad corners) | Moderate–High |
| **Determinism** | **Bit-for-bit** across `-j 1`, `-j N`, batch | Thread/CUDA-dependent in places | Typically deterministic | Typically deterministic |
| **License** | **MPL-2.0** | **MPL-2.0** | BSD-2-Clause | Apache-2.0 |

<p align="center">
  <img src="https://raw.githubusercontent.com/Norman-Francois/cctag-rs/master/docs/assets/marker_anatomy.svg" alt="Anatomy of a 3-crown CCTag marker showing concentric crowns, white quiet zone, canonical ellipse parameters, and homography convention" width="92%" />
</p>

---

## Scope & Measured Performance

!!! note "Explicit project scope"
    - **CPU-only:** multi-threaded via `rayon`, with no GPU/CUDA backend.
    - **2D detection & geometry only:** `cctag-rs` does **not** include built-in 6-DoF pose estimation (PnP). It outputs sub-pixel centers, concentric ellipses, image-to-plane homographies, quality scores, and 0-based IDs ready for Metashape, Meshroom, COLMAP, or your own solver.

| Benchmark | Result | Peak RAM / Notes |
| :--- | :---: | :--- |
| Official fixtures `01.png` & `02.png` (`1920×1440`, 11 markers) | **11/11** (`prec=1.0000`, `rec=1.0000`) | **`5.06×`** vs C++ (`159.8` vs `808.3 ms`), median Δ `0.195 px` (incl. ADR-0035 `L=0` fix; edge `#16` C++ TBB jitter `0.04–1.27 px`) |
| Synthetic 3-crown sweeps (`66` images, `264` GT markers) | **209/264** (`0 FP`, **`100.0%`** prec.) vs C++ `211/264` (`1 FP`) | **`10.00×`** vs C++ (`1.82` vs `18.21 s`), GT median **`0.0920 px`** vs `0.2266 px` C++ (`66.1` vs `135.4 MB` RSS) |
| `8×8` oversampled synthetic targets (exact ground truth) | **3/3** (`L=0` & multi-level) | Center error `0.021–0.131 px` |
| `fixtures/golden/01.png` (`ADR-0040..0042` release speedup) | `641.4 → 252.6 ms` (`-j 1`, **2.54×**) | `178.5 → 109.5 ms` (`-j 0`, **1.63×**), byte-identical JSON |
| `fixtures/golden/02.png` (`ADR-0040..0042` release speedup) | `660.1 → 268.1 ms` (`-j 1`, **2.46×**) | `182.7 → 122.7 ms` (`-j 0`, **1.49×**), byte-identical JSON |
| Single 24 MP image (`6016×4000`, `-j 0`, *pre-ADR-0040..0042 baseline*) | **`~2.10 s` (`3.37×`)** | **`~760 MiB`** RSS |
| Batch 24 MP (`-j 0 --max-concurrent-images 2`, *pre-ADR-0040..0042 baseline*) | **`~1.45 s/image` (`~5×`)** | **`~2.45 GiB`** RSS |
