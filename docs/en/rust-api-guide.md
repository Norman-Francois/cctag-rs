# Rust Developer Guide (`cctag-core`)

This guide documents programmatic usage of the `cctag-core` library: Cargo integration, high-level API, batch processing, resource management, geometric use of ellipses and homographies, error handling, and low-level access for instrumentation.

---

## 1. Installation and Cargo Features

In `Cargo.toml`:

```toml
[dependencies]
cctag-core = { path = "crates/cctag-core" }
image = "0.25"
```

### Cargo features (`parallel` and `overlay`)

| Feature | Enabled by default | Effect |
| :--- | :---: | :--- |
| `parallel` | **Yes** | Enables `rayon` for intra-image (S1, S2, S3, S7) and inter-image (`detect_batch`) parallelism. |
| `overlay` | **No** | Enables the pure-Rust `cctag_core::overlay` module (`OverlayStyle`, `draw_markers`, `render_overlay`) on `image::RgbImage` with zero extra dependencies. |

To embed `cctag-core` without `rayon` (minimal target, strict single-threaded, WebAssembly/embedded):

```toml
[dependencies]
cctag-core = { path = "crates/cctag-core", default-features = false }
```

Even with `default-features = false`, the crate compiles without warnings and exposes the exact same public API (`Params::num_threads` simply becomes a no-op, except validation of `Some(0)`, which is still rejected).

---

## 2. Public API Map

The root API of `cctag_core` (`crates/cctag-core/src/lib.rs`) is intentionally **flat**: no required traits, no lifetimes, and no generics in public signatures ([ADR-0001](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0001-workspace-core-cli.md)).

### Entry-point functions

| Function | Signature | Usage |
| :--- | :--- | :--- |
| `detect` | `(image: &GrayImage, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects on an image using the built-in bank (`n_crowns = 3` or `4`). |
| `detect_with_bank` | `(image: &GrayImage, params: &Params, bank: &MarkerBank) -> Result<Vec<DetectedMarker>>` | Detects with a custom or preloaded bank. |
| `detect_file` | `(path: impl AsRef<Path>, params: &Params) -> Result<Vec<DetectedMarker>>` | Loads a file from disk (PNG/JPEG/TIFF/BMP) and detects directly. |
| `detect_image` | `(image: &DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects from a `DynamicImage` (converted to luminance). |
| `detect_raw_gray` | `(data: &[u8], width: u32, height: u32, stride: usize, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects on a raw 8-bit buffer with *stride* (camera/GStreamer/FFI). |
| `detect_raw_rgb` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects on a raw RGB24 buffer (`width * height * 3`, BT.601 luminance without color copy). |
| `detect_raw_bgr` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects on a raw BGR24 buffer (OpenCV order, without color copy). |
| `detect_raw_rgba` / `detect_raw_bgra` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Detects on 4-channel buffers (`width * height * 4`, alpha ignored). |
| `color_buffer_to_gray` | `(data: &[u8], width: u32, height: u32, channels: usize, bgr: bool) -> Result<GrayImage>` | Direct `1\|3\|4`-channel (RGB or BGR) conversion to BT.601 luminance. |
| `detect_batch` | `(images: &[&GrayImage], params: &Params) -> Result<Vec<Result<Vec<DetectedMarker>>>>` | Bounded parallel batch processing (input order preserved). |
| `detect_batch_with_bank` | `(images: &[&GrayImage], params: &Params, bank: &MarkerBank) -> Result<Vec<Result<Vec<DetectedMarker>>>>` | Batch processing with an explicit reused bank (no reload). |
| `render_marker_gray` / `_with_cross` | `(id, n_crowns, size_px, margin_ratio[, add_cross]) -> Result<GrayImage>` | Generates an `8×8` supersampled target (with optional centered gray cross). |
| `render_marker_svg` / `_with_cross` | `(id, n_crowns, outer_radius_mm, margin_mm, show_id_label[, add_cross]) -> Result<String>` | Generates a vector SVG target in millimeters (with optional centered gray cross). |

### Public types re-exported at the root

- [`Params`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/params.rs) — full configuration (33 fields, `Default`, `Serialize`, `Deserialize`).
- [`MarkerBank`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/bank.rs) & `MAX_IDENTIFICATION_DISTANCE` (`0.6`) — signature bank.
- [`DetectedMarker`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/lib.rs) — complete result for a detected marker.
- [`DetectionStatus`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/lib.rs) — `Reliable`, `Unidentified`, `NoSelectedCuts`, `Rejected`.
- [`Ellipse`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/geom/ellipse.rs) — `center: Point2`, `a: f32`, `b: f32`, `angle: f32`.
- [`Point2`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/geom/point.rs) — `x: f32`, `y: f32` (vector arithmetic included).
- [`EdgePoint`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/geom/edge_point.rs) & `EdgeId` (`u32`).
- [`CctagError`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/error.rs) & `Result<T>`.
- `Scalar` (`type Scalar = f32`).

---

## 3. Practical Examples

### Example 1: Direct file detection, `Params` presets, and helpers

```rust
use cctag_core::{detect_file, Params};

fn scan(path: &str) -> cctag_core::Result<()> {
    let params = Params::three_crowns().with_threads(Some(4));
    for m in detect_file(path, &params)?.into_iter().filter(|m| m.is_reliable()) {
        let outer = m.outer_ellipse().expect("valid marker");
        println!(
            "id={} center=({:.3}, {:.3}) a={:.2} b={:.2} lvl={} q={:.3}",
            m.id.unwrap(),
            m.center.x,
            m.center.y,
            outer.a,
            outer.b,
            m.pyramid_level,
            m.quality
        );
    }
    Ok(())
}
```

### Example 2: Advanced configuration and JSON serialization (`serde`)

`Params` derives `Serialize` and `Deserialize` with `#[serde(default)]`, so you only need to override a few keys in a config file:

```rust
use cctag_core::Params;

fn load_params(json_str: &str) -> Result<Params, Box<dyn std::error::Error>> {
    let params: Params = serde_json::from_str(json_str)?;
    params.validate()?;
    Ok(params)
}
```

Example of valid partial JSON:

```json
{
  "n_crowns": 3,
  "num_threads": 4,
  "max_concurrent_images": 2,
  "number_of_multires_layers": 5,
  "number_of_processed_multires_layers": 5
}
```

### Example 3: Batch processing (`detect_batch`) and RAM/CPU control

```rust
use cctag_core::{detect_batch_with_bank, DetectionStatus, MarkerBank, Params};
use image::GrayImage;

fn process_sequence(frames: &[GrayImage]) -> cctag_core::Result<()> {
    let refs: Vec<&GrayImage> = frames.iter().collect();
    let bank = MarkerBank::new(3)?;

    let params = Params {
        n_crowns: 3,
        num_threads: Some(8),       // dedicated pool of 8 threads
        max_concurrent_images: 2,   // at most 2 images processed simultaneously
        ..Params::default()
    };

    let per_image_results = detect_batch_with_bank(&refs, &params, &bank)?;
    for (frame_idx, res) in per_image_results.into_iter().enumerate() {
        match res {
            Ok(markers) => {
                let n_ok = markers
                    .iter()
                    .filter(|m| m.status == DetectionStatus::Reliable)
                    .count();
                println!("frame {frame_idx}: {n_ok} reliable markers");
            }
            Err(err) => eprintln!("frame {frame_idx}: failed ({err})"),
        }
    }
    Ok(())
}
```

> [!IMPORTANT]
> **Integrating into your own Rayon pool**: if your application already calls `cctag_core::detect()` from inside a `par_iter()` loop, `cctag-core` automatically detects the active Rayon worker (`rayon::current_thread_index().is_some()`) and **never creates a nested pool**, even when `params.num_threads = Some(n)`. If you decode 24 MP images upstream, still limit the number of images kept live in memory at once (see the `chunks` strategy used by `detect_batch`).

### Example 4: Custom bank and 0-based / 1-based mapping

```rust
use cctag_core::{detect_with_bank, MarkerBank, Params};
use std::io::Cursor;

fn custom_bank_example(img: &image::GrayImage) -> cctag_core::Result<()> {
    let text = "\
        2.000000 1.666667 1.428571 1.250000 1.111111\n\
        2.500000 1.818182 1.538462 1.250000 1.111111\n";
    let bank = MarkerBank::from_reader(Cursor::new(text))?;

    // Note:
    // - bank.identify(&ratios) returns 1-based (Ok(1) or Ok(2)), matching CCTagMarkersBank::identify()
    // - DetectedMarker::id returns 0-based (Some(0) or Some(1)), matching CCTag::id()
    let id_1based = bank.identify(&[2.5, 1.82, 1.54, 1.25, 1.11])?;
    assert_eq!(id_1based, 2);

    let markers = detect_with_bank(img, &Params::default(), &bank)?;
    let _ = markers;
    Ok(())
}
```

### Example 5: Using `Ellipse` and `homography`

#### `Ellipse` invariants

Every `Ellipse` constructed by `Ellipse::new` guarantees:
- `a >= b > 0.0` (`a` = semi-major axis, `b` = semi-minor axis, in pixels in the original image frame);
- `angle ∈ (-π/2, π/2]` in radians (orientation of the semi-major axis).

Geometric methods available on `Ellipse` (`crates/cctag-core/src/geom/ellipse.rs`):
- `conic(&self) -> Matrix3<f32>` and `Ellipse::from_conic(&conic)`;
- `algebraic_distance(&self, p: Point2) -> f32`;
- `polar_distance(&self, p: Point2) -> f32` and `radial_distance(&self, p: Point2) -> f32`;
- `is_in_ellipse(&self, p: Point2) -> bool`;
- `intersect_horizontal(&self, y: f32) -> Vec<f32>`;
- `rasterize_perimeter(&self) -> usize`.

#### Using `DetectedMarker::homography`

`marker.homography` is a `3×3` matrix stored in *row-major* order, representing the **image → marker plane** transform (where the physical marker is centered at `(0, 0)` with outer radius `1.0`).

```rust
use cctag_core::{DetectedMarker, Point2};

/// Projects an image point (px) into the normalized marker plane frame.
fn image_to_marker_plane(marker: &DetectedMarker, p: Point2) -> Option<Point2> {
    let h = &marker.homography;
    let x = h[0] * p.x + h[1] * p.y + h[2];
    let y = h[3] * p.x + h[4] * p.y + h[5];
    let w = h[6] * p.x + h[7] * p.y + h[8];
    if w.abs() <= f32::EPSILON {
        None
    } else {
        Some(Point2::new(x / w, y / w))
    }
}
```

### Example 6: Exhaustive error handling (`CctagError`)

```rust
use cctag_core::{detect, CctagError, Params};

fn handle_errors(img: &image::GrayImage, params: &Params) {
    match detect(img, params) {
        Ok(markers) => println!("{} markers found", markers.len()),
        Err(CctagError::Config(msg)) => eprintln!("Invalid parameters: {msg}"),
        Err(CctagError::InvalidImage(msg)) => eprintln!("Invalid image: {msg}"),
        Err(CctagError::Bank(msg)) => eprintln!("Bank error: {msg}"),
        Err(CctagError::EllipseFitting(msg)) => eprintln!("Conic fitting: {msg}"),
        Err(CctagError::Identification(msg)) => eprintln!("Identification: {msg}"),
        Err(CctagError::Io(err)) => eprintln!("I/O error: {err}"),
    }
}
```

---

## 4. Low-Level Access (Research, Instrumentation, Step-by-Step)

The internal modules of `cctag_core` are publicly exposed for unit tests, benchmarks, and step-by-step inspection:

- `cctag_core::imaging`: `Pyramid`, `PyramidLevel`, `canny`, `EdgeMap`, `EdgePointCollection`.
- `cctag_core::detection`: `vote`, `VoteResult`, `build_candidates`, `build_candidates_with_rng`, `finalize_level_markers_with_rng`, `fit_ellipse`, `fit_ellipse_points`, `Pcg32`, `median`.
- `cctag_core::identify`: `PreparedMarker`, `OuterPoint`, `identify_prepared`.

A full instrumentation example that runs and exports intermediate outputs **S1 to S7** is provided in [dump_stages.rs](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/examples/dump_stages.rs):

```bash
cargo run --release --example dump_stages -p cctag-core -- <input.gray> 3 /tmp/out_rs 4
```

---

## 5. FFI-Oriented Design (Python / C / R)

Per [ADR-0001](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0001-workspace-core-cli.md) and section 10 of the [Architecture Document](architecture-document.md):
- No type exposed by `detect` / `detect_batch` contains generics, trait objects (`dyn`), or lifetimes (`'a`).
- A `cctag-ffi` crate can directly expose `detect` on a raw buffer `(data: *const u8, width: u32, height: u32)` to C (`extern "C"`), Python (`PyO3` / `maturin`), or R (`extendr`) without modifying `cctag-core`.
