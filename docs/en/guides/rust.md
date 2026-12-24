# Rust Guide (`cctag-core`)

`cctag-core` is a **100% pure-Rust** library with **`#![forbid(unsafe_code)]`**, **MSRV `1.85`**, and a flat, FFI-friendly root public API (no generics, lifetimes, or trait bounds in core detection signatures).

!!! tip "Native Rust API Reference (`docs.rs`)"
    For complete, searchable type signatures, trait implementations, constants, and verified doc-tests, use **[docs.rs/cctag-core ↗](https://docs.rs/cctag-core)** — or build locally with:

    ```bash
    cargo doc -p cctag-core --all-features --no-deps --open
    ```

    New to `cctag-core`? Start with the **[Rust Quickstart Tutorial](../tutorials/rust-quickstart.md)**.

---

## 1. Cargo Configuration & Feature Flags

```toml
[dependencies]
cctag-core = "0.1"
image = "0.25"
```

| Feature | Default | Description |
| :--- | :---: | :--- |
| `parallel` | **Yes** | Intra-image and batch CPU parallelism via `rayon`. |
| `serde` | **Yes** | `Serialize` / `Deserialize` derives on public structs and enums. |
| `image-io` | **Yes** | PNG, JPEG, TIFF, and BMP codecs plus `detect_file` and `Detector::detect_file`. |
| `pdf` | **Yes** | Pure-Rust multi-page vector PDF 1.4 marker sheet generator via `pdf-writer` (`render_marker_sheet_pdf`, `PaperSize`, `PdfSheetOptions`). |
| `overlay` | No | Pure-Rust visual overlay helpers (`cctag_core::overlay`). |
| `internals` | No | Exposes low-level modules `imaging`, `detection`, and `identify` (not covered by semver guarantees). |

```toml
# Minimal, single-threaded, zero-codec build (e.g., WASM or embedded):
cctag-core = { version = "0.1", default-features = false }

# Overlay rendering without disk codecs:
cctag-core = { version = "0.1", default-features = false, features = ["overlay"] }
```

!!! tip "Release Profile Tip (ADR-0042)"
    Downstream Rust binaries do **not** inherit `cctag-rs`'s `[profile.release]`. For peak cross-crate inlining across `cctag-core` and `nalgebra`, add the following to your application's `Cargo.toml`:

    ```toml
    [profile.release]
    lto = "thin"
    codegen-units = 1
    ```

---

## 2. Reusable `Detector` API (Recommended)

When processing more than one frame, construct a `Detector` once to validate `Params` and preload the `MarkerBank` a single time:

```rust
use cctag_core::{DetectionStatus, Detector, Params};

fn main() -> cctag_core::Result<()> {
    let params = Params::three_crowns()
        .with_threads(None)            // auto: all CPU cores
        .with_max_concurrent_images(2) // bound peak RAM in batch mode
        .with_layers(4);

    let detector = Detector::new(params)?;
    let markers = detector.detect_file("fixtures/golden/01.png")?;

    for m in markers {
        if m.status == DetectionStatus::Reliable {
            println!(
                "id={:?} center=({:.2}, {:.2}) quality={:.3} level={}",
                m.id, m.center.x, m.center.y, m.quality, m.pyramid_level
            );
        }
    }
    Ok(())
}
```

Use `Detector::with_bank(params, bank)` to reuse a custom signature bank loaded via `MarkerBank::from_reader(...)`.

!!! note "Custom banks & 0-based vs 1-based IDs"
    `MarkerBank::from_reader` reads one whitespace-separated ratio signature per line (`2N - 1` floats). Calling `bank.identify(&ratios)` returns **1-based** IDs (`1..=32`) to match upstream `alicevision/CCTag`, while `bank.identify_zero_based(&ratios)` and `DetectedMarker::id` return **0-based** IDs (`0..=31`).

!!! important "Integrating into an existing Rayon pool"
    If your application already calls `cctag_core::detect()` from inside a `par_iter()` loop, `cctag-core` detects the active Rayon worker (`rayon::current_thread_index().is_some()`) and never creates a nested thread pool, even when `params.num_threads = Some(n)`.

### Partial JSON Configuration (`feature = "serde"`)

`Params` derives `Serialize` and `Deserialize` with `#[serde(default)]`, so config files only need to specify overridden fields:

```rust
use cctag_core::Params;

fn load_params(json_str: &str) -> Result<Params, Box<dyn std::error::Error>> {
    let params: Params = serde_json::from_str(json_str)?;
    params.validate()?;
    Ok(params)
}
```

### Methods on `Detector`

- `detector.detect(&gray_image)` — `&image::GrayImage`
- `detector.detect_image(&dynamic_image)` — `&image::DynamicImage` (converted to 8-bit luma)
- `detector.detect_file(path)` — requires `feature = "image-io"`
- `detector.detect_raw_gray(data, width, height, stride)` — 8-bit grayscale with explicit row stride
- `detector.detect_raw_rgb(data, width, height)` — RGB24 (`w * h * 3`)
- `detector.detect_raw_bgr(data, width, height)` — OpenCV BGR24 (`w * h * 3`, zero extra copy)
- `detector.detect_raw_rgba(data, width, height)` — RGBA32 (`w * h * 4`, alpha ignored)
- `detector.detect_raw_bgra(data, width, height)` — OpenCV BGRA32 (`w * h * 4`, alpha ignored)
- `detector.detect_batch(&[&img1, &img2, ...])` — parallel chunked batch, input order preserved
- `detector.params()` / `detector.bank()` — read-only accessors

---

## 3. Free Functions

For one-off calls, equivalent free functions are exported at the crate root:

```rust
use cctag_core::{
    detect, detect_batch, detect_file, detect_raw_bgr, detect_raw_bgra,
    detect_raw_gray, detect_raw_rgb, detect_raw_rgba, detect_with_bank,
    Params,
};
```

- `detect(&gray, &params)` and `detect_with_bank(&gray, &params, &bank)`
- `detect_file(path, &params)` *(requires `feature = "image-io"`)*
- `detect_image(&dynamic_image, &params)`
- `detect_raw_gray(data, width, height, stride, &params)`
- `detect_raw_rgb`, `detect_raw_bgr`, `detect_raw_rgba`, `detect_raw_bgra`
- `color_buffer_to_gray(data, width, height, channels, bgr)` — OpenCV-compatible BT.601 grayscale conversion helper
- `detect_batch(&[&img1, &img2], &params)` and `detect_batch_with_bank(...)`

### Root Types & Constants

In addition to `Detector`, `Params`, `MarkerBank`, `DetectedMarker`, `DetectionStatus`, `Ellipse`, `PaperSize`, `PdfSheetOptions`, and `CctagError` / `Result`, the crate root re-exports:

- `Scalar` (`f32` alias used throughout the pipeline)
- `Point2` (affine 2D pixel coordinate struct)
- `EdgeId` (`u32` edge index) and `EdgePoint` (Canny edge point with gradient and voting metadata)
- `MAX_IMAGE_DIMENSION` (`32_768` pixels max width/height)
- `MAX_IDENTIFICATION_DISTANCE` (`0.6` Euclidean distance threshold in `MarkerBank::identify`)

See **[Parameters Reference](../reference/parameters.md)** for all 33 `Params` fields and **[Compatibility & Stability](../reference/compatibility.md)** for `#[non_exhaustive]` and `0.x` SemVer guarantees.

---

## 4. `#[non_exhaustive]` Matching on `DetectionStatus` & `CctagError`

Both `DetectionStatus` and `CctagError` are marked `#[non_exhaustive]` so future versions can add variants without breaking downstream code. Always include a wildcard `_` arm:

```rust
use cctag_core::{CctagError, DetectionStatus};

fn status_label(status: DetectionStatus) -> &'static str {
    match status {
        DetectionStatus::Reliable => "Reliable",
        DetectionStatus::Unidentified => "Unidentified",
        DetectionStatus::NoSelectedCuts => "NoSelectedCuts",
        DetectionStatus::Rejected => "Rejected",
        _ => "Unknown",
    }
}

fn describe_error(err: &CctagError) -> &'static str {
    match err {
        CctagError::Config(_) => "invalid configuration",
        CctagError::InvalidImage(_) => "invalid image input",
        CctagError::Bank(_) => "marker bank error",
        CctagError::EllipseFitting(_) => "ellipse fitting error",
        CctagError::Identification(_) => "identification error",
        CctagError::Io(_) => "I/O error",
        _ => "other cctag error",
    }
}
```

`CctagError` implements `Send + Sync + 'static`, so it composes seamlessly with `anyhow`, `eyre`, and multi-threaded executors.

---

## 5. Geometry Helpers on `DetectedMarker`

Every `DetectedMarker` provides convenient geometric helpers:

- `m.is_reliable()` — `true` iff `m.status == DetectionStatus::Reliable`
- `m.outer_ellipse()` / `m.inner_ellipse()` — references to the outermost / innermost `Ellipse` (`a >= b > 0`, `angle ∈ (-π/2, π/2]`)
- `m.image_to_plane(point)` — projects `(x, y)` pixels to the normalized marker plane (outer circle = unit circle)
- `m.plane_to_image(point)` — inverse projection via `m.homography` (row-major `image → plane`)
- `m.quad_corners()` — projects the circumscribed square `[-1, 1]²` into image coordinates
- `m.bounding_box()` — axis-aligned `(min, max)` bounding box of the outer ellipse

### `Ellipse` Invariants & Methods

Every `Ellipse` enforces `a >= b > 0.0` (semi-major / semi-minor axes in pixels) and `angle ∈ (-π/2, π/2]` radians. Key helpers on `Ellipse`:

- `conic()` / `Ellipse::from_conic(&m)` — normalized `3×3` conic matrix representation
- `area()` / `eccentricity()` / `bounding_box()` — geometric metrics
- `sample_points(n)` — uniform angular contour sampling
- `contains(p)` / `is_in_ellipse(p)` — interior membership test
- `algebraic_distance(p)` / `polar_distance(p)` / `radial_distance(p)` — distance helpers

---

## 6. Printable Targets (PNG, SVG, and PDF 1.4 Sheets)

`cctag-core` generates exact calibration targets in pure Rust (PDF sheets use `pdf-writer`, with **no native C/C++ dependencies**):

```rust
use cctag_core::{
    render_marker_gray, render_marker_gray_with_cross,
    render_marker_sheet_pdf, render_marker_svg, render_marker_svg_with_cross,
    PaperSize, PdfSheetOptions,
};

fn main() -> cctag_core::Result<()> {
    // 1. 8x8 oversampled raster PNG (GrayImage)
    let png = render_marker_gray(0, 3, 512, 0.15)?;
    let _png_cross = render_marker_gray_with_cross(0, 3, 512, 0.15, true)?;

    // 2. Vector SVG in millimeters
    let svg = render_marker_svg(0, 3, 50.0, 15.0, true)?;
    let _svg_cross = render_marker_svg_with_cross(0, 3, 50.0, 15.0, true, true)?;

    // 3. Multi-page vector PDF 1.4 sheet with crop marks and 50 mm ruler
    let ids: Vec<usize> = (0..32).collect();
    let pdf_options = PdfSheetOptions {
        paper: PaperSize::A4, // A4, Letter, or A3
        outer_radius_mm: 35.0,
        cell_margin_mm: 12.0,
        page_margin_mm: 12.0,
        show_id_label: true,
        add_cross: false,
        crop_marks: true,
        show_ruler: true,
    };
    let pdf_bytes = render_marker_sheet_pdf(&ids, 3, &pdf_options)?;
    println!("PNG {}x{}, SVG {} bytes, PDF {} bytes", png.width(), png.height(), svg.len(), pdf_bytes.len());
    Ok(())
}
```

### Runnable Rust Examples

Explore the ready-to-run examples in [`crates/cctag-core/examples/`](https://github.com/Norman-Francois/cctag-rs/tree/master/crates/cctag-core/examples):

```bash
cargo run --release -p cctag-core --example detect_single
cargo run --release -p cctag-core --example detect_batch
cargo run --release -p cctag-core --example generate_targets
```

### Low-Level Instrumentation (`feature = "internals"`)

Enable `features = ["internals"]` to access `cctag_core::imaging`, `cctag_core::detection`, and `cctag_core::identify` for research or stage-by-stage comparisons (not covered by semver guarantees):

```bash
cargo run --release --features internals -p cctag-core --example dump_stages -- <input.gray> 3 /tmp/out_rs 4
```

---

## 7. C FFI and WebAssembly

Full references: [C / C++ API Reference](../reference/c-api.md) and [WebAssembly API Reference](../reference/wasm-api.md).

Beyond Rust, Python, and the CLI, the repository provides two lightweight companion crates:

- **C ABI (`cctag-c`)**: builds `cdylib`, `staticlib`, and `rlib` with zero extra external dependencies. Public C header: [`crates/cctag-c/include/cctag.h`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-c/include/cctag.h). Exposes `cctag_version`, `cctag_params_default`, `cctag_params_preset`, reusable `CctagDetector` (`cctag_detector_new`, `cctag_detector_detect_gray/rgb/bgr`, `cctag_detector_free`), one-shot `cctag_detect_gray/rgb/bgr`, strided `cctag_detect_rgb_strided`/`cctag_detect_bgr_strided`, and `cctag_result_free`, with null-pointer checks and `catch_unwind` at the FFI boundary.
- **WebAssembly (`cctag-wasm`) & Interactive Web Demo (`web/`)**: compiles `cctag-core` with `default-features = false, features = ["serde", "overlay"]` via `wasm-bindgen`, powering the browser demo in [`web/`](https://github.com/Norman-Francois/cctag-rs/tree/master/web) (live at [norman-francois.github.io/cctag-rs/demo/](https://norman-francois.github.io/cctag-rs/demo/)). Build instructions: [`crates/cctag-wasm/README.md`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-wasm/README.md).
