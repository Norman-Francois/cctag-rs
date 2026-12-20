# cctag-rs

**`cctag-rs`** is a **100% pure-Rust**, deterministic, and parallelized implementation of [alicevision/CCTag](https://github.com/alicevision/CCTag) — a concentric circular fiducial marker detector and identifier designed for **photogrammetry, robotics, camera calibration, and metrology** (Calvet et al., CVPR 2016).

No OpenCV. No Eigen. No Boost. No CUDA. Just a fast, memory-bounded detector available from the **command line**, **Python**, **Rust**, **C**, and **WebAssembly**.

> Documentation française disponible dans [`docs/fr/`](https://github.com/Norman-Francois/cctag-rs/tree/master/docs/fr).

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

## Why `cctag-rs`?

Square binary tags such as **AprilTag** and **ArUco** are great general-purpose fiducials when images are sharp and you need large dictionaries. **CCTag** uses concentric alternating black-and-white circular crowns encoded by their **radii ratios** — it was built specifically for **motion blur, defocus, and extreme oblique perspective**, where square corners disappear first.

| Property | `cctag-rs` (Rust / Python / CLI) | `alicevision/CCTag` (C++) | AprilTag | ArUco (OpenCV) |
| :--- | :--- | :--- | :--- | :--- |
| **Installation** | `cargo`, `pip`, or prebuilt binary | CMake build or vcpkg/conda | C/Python bindings or `apriltag-rs` | Bundled with OpenCV |
| **Native dependencies** | **None** (100% pure Rust) | Boost, Eigen, OpenCV *(opt. CUDA)* | None / C compiler | OpenCV |
| **Motion blur & defocus** | **Very high** (concentric voting) | **Very high** (concentric voting) | Moderate (corner-based) | Moderate (corner-based) |
| **Strong perspective** | **Very high** (up to `a/b ≤ 8.0`) | **Very high** (up to `a/b ≤ 8.0`) | Good | Good |
| **Sub-pixel center accuracy** | **`0.02–0.13 px`** synthetic, `≤ 0.38 px` vs oracle | High (level-0 `+0.5 px` offset) | High (quad corners) | Moderate–High |
| **Determinism** | **Bit-for-bit** across `-j 1`, `-j N`, batch | Thread/CUDA-dependent in places | Typically deterministic | Typically deterministic |
| **License** | **MPL-2.0** | **MPL-2.0** | BSD-2-Clause | Apache-2.0 |

---

## Try It in 30 Seconds

Generate a printable target and immediately detect it — no external sample image required:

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

## Scope & Current Limitations

!!! note "Explicit project scope"
    - **CPU-only:** multi-threaded via `rayon`, with no GPU/CUDA backend.
    - **2D detection & geometry only:** `cctag-rs` does **not** include built-in 6-DoF pose estimation (PnP). It outputs sub-pixel centers, concentric ellipses, image-to-plane homographies, quality scores, and 0-based IDs ready to feed into Agisoft Metashape, AliceVision/Meshroom, COLMAP, or your own camera calibration solver.

---

## Measured Accuracy & Performance

### Validation Accuracy

| Benchmark | Result | Notes |
| :--- | :---: | :--- |
| Official fixtures `01.png` & `02.png` (`1920×1440`, 11 markers) | **11/11** (`prec=1.0000`, `rec=1.0000`) | S1–S3 parity `1.0000`, max delta `0.35 px` (`01.png`) / `0.38 px` (`02.png`) |
| `8×8` oversampled synthetic targets (exact ground truth) | **3/3** (`L=0` & multi-level) | Center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center) |

### 24 MP Scaling (`6016×4000`, 12-thread CPU)

| Mode | Wall Time / Throughput | Peak RAM (RSS) |
| :--- | :---: | :---: |
| Single 24 MP image — sequential (`-j 1`) | `~7.06 s` | `~759 MiB` |
| Single 24 MP image — 4 threads (`-j 4`) | `~2.73 s` (`2.59×`) | `~737 MiB` |
| Single 24 MP image — auto 12 threads (`-j 0`) | **`~2.10 s` (`3.37×`)** | **`~760 MiB`** |
| Batch 24 MP (`-j 0 --max-concurrent-images 2`) | **`~1.45 s/image` (`~5×`)** | **`~2.45 GiB`** |

---

## Choose Your Path

<div class="grid cards" markdown>

-   🧭 **New to `cctag-rs`?**

    ---

    Install in 1 minute and complete your first printable-sheet photogrammetry survey step by step.

    [Getting Started](getting-started.md) · [First Survey Tutorial](tutorials/first-survey.md)

-   🧰 **Cookbook (10 Recipes)**

    ---

    Copy-pasteable CLI, Python & Rust recipes: 24 MP batches, OpenCV webcam, 16-bit TIFF, PDF sheets, FastAPI, homographies.

    [Open the Cookbook](cookbook.md)

-   🔍 **CLI & Photogrammetry**

    ---

    Batch folders, `init-config`, shell completions, and native exports for Metashape, Meshroom, and COLMAP.

    [CLI Guide](cli-guide.md) · [Photogrammetry Workflows](photogrammetry-workflows.md)

-   🐍 **Python / Data / OpenCV**

    ---

    NumPy, zero-copy `BGR`, `bytes`/`BytesIO`, `iter_detect_batch` + `tqdm`, harmonized Pandas/Polars tables, `mypy --strict`.

    [Python Guide](python-guide.md)

-   ⚙️ **Rust, C & WebAssembly**

    ---

    Reusable `Detector`, `#![forbid(unsafe_code)]`, optional feature flags, C ABI (`cctag-c`), and browser demo (`cctag-wasm`).

    [Rust Guide](rust-guide.md) · [Live WASM Demo](https://norman-francois.github.io/cctag-rs/demo/)

-   🔧 **Troubleshooting & Reference**

    ---

    Visual decision flowchart for missed targets, `--debug-dir` recipes, all 33 `Params` fields, and S1–S7 internals.

    [Troubleshooting & FAQ](troubleshooting.md) · [Parameters](parameters.md) · [Architecture](architecture.md)

</div>
