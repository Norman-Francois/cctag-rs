# Tutorial: Rust Quickstart (`cctag-core`)

This short tutorial gets you from an empty Rust binary to detecting CCTag markers, handling errors idiomatically, and projecting points through a marker's homography.

---

## Step 1 — Add Dependencies

Add `cctag-core` (MSRV **`1.85`**) and `image` to `Cargo.toml`:

```toml
[dependencies]
cctag-core = "0.1"
image = "0.25"
```

---

## Step 2 — Generate & Detect a Marker

Put the following in `src/main.rs`:

```rust
use cctag_core::{render_marker_gray, DetectionStatus, Detector, Params, Point2};

fn main() -> cctag_core::Result<()> {
    // 1. Render a synthetic 512x512 3-crown target (ID 7)
    let img = render_marker_gray(7, 3, 512, 0.15)?;

    // 2. Build a reusable detector (validates Params and loads the MarkerBank once)
    let params = Params::three_crowns()
        .with_threads(None)            // auto: all CPU cores
        .with_max_concurrent_images(2);
    let detector = Detector::new(params)?;

    // 3. Run detection
    let markers = detector.detect(&img)?;

    for m in &markers {
        match m.status {
            DetectionStatus::Reliable => {
                println!(
                    "ID {:?} at ({:.2}, {:.2}) | quality={:.3} | level={}",
                    m.id, m.center.x, m.center.y, m.quality, m.pyramid_level
                );

                // Project center -> normalized marker plane -> back to pixels
                if let Some(plane) = m.image_to_plane(m.center) {
                    let back = m.plane_to_image(plane).unwrap_or(Point2::default());
                    println!("  plane=({:.4}, {:.4}) roundtrip=({:.2}, {:.2})", plane.x, plane.y, back.x, back.y);
                }
            }
            DetectionStatus::Unidentified => {
                println!("Unidentified candidate at ({:.2}, {:.2})", m.center.x, m.center.y);
            }
            // DetectionStatus is #[non_exhaustive]: always include a wildcard arm
            _ => {}
        }
    }

    Ok(())
}
```

Run it in release mode:

```bash
cargo run --release
```

Expected output (values may differ slightly on the last decimal):

```text
ID Some(7) at (255.98, 255.98) | quality=3.xx | level=0
  plane=(0.0000, 0.0000) roundtrip=(255.98, 255.98)
```

---

## Step 3 — Detect from Disk or OpenCV Buffers

When you have real files on disk (with the default `image-io` feature enabled):

```rust
let markers = detector.detect_file("fixtures/golden/01.png")?;
```

When integrating with cameras, video decoders, or C/FFI pipelines without copying into an `image::GrayImage`:

```rust
// Strided grayscale buffer (bytes_per_row >= width)
// let markers = detector.detect_raw_gray(&gray_buf, width, height, stride)?;

// OpenCV BGR24 buffer (zero extra channel copy)
// let markers = detector.detect_raw_bgr(&bgr_buf, width, height)?;
```

---

## Next Steps

- **[Rust Guide](../guides/rust.md)** — feature flags, batch detection, custom marker banks, partial JSON configs, PDF/SVG generation, and `internals`.
- **[Rust API Reference (`docs.rs`) ↗](https://docs.rs/cctag-core)** — complete generated `rustdoc` with every struct, method, constant, and doc-test.
- **[Parameters Reference](../reference/parameters.md)** — all 33 `Params` fields and validation rules.
