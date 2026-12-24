# Troubleshooting & FAQ

When a marker is not detected on a real photograph, it almost always comes down to **one of six physical or configuration causes**. Use the visual guide, flowchart, and diagnostic command below to pinpoint it in under a minute.

<p align="center">
  <img src="https://raw.githubusercontent.com/Norman-Francois/cctag-rs/master/docs/assets/capture_quality_guide.svg" alt="Six-panel visual guide comparing ideal CCTag capture against small size, missing white quiet zone, extreme tilt, low contrast/glare, and dark 16-bit TIFF" width="96%" />
</p>

---

## Decision Flowchart: "Why wasn't my marker detected?"

```mermaid
flowchart TD
    A["Marker missing from output"] --> B["Re-run with: --all --debug-dir ./debug"]
    B --> C{"Did --debug-dir overlay\ndraw an orange ellipse\non the marker?"}
    C -- "Yes (localized, not Reliable)" --> D{"Check marker status\nin debug summary JSON"}
    D -- "Unidentified" --> E["Wrong crown count (3 vs 4),\nwrong custom bank, or\nclipped/warped inner rings"]
    D -- "NoSelectedCuts" --> F["Missing white guard margin,\nstrong glare/occlusion, or\nextreme blur on outer ring"]
    D -- "Rejected" --> G["Angle too oblique (a/b > 8)\nor too few edge points (< 50 px)"]
    C -- "No (no candidate at all)" --> H{"Check luma_contrast_range\nand image bit depth"}
    H -- "16-bit dark image" --> I["Add --normalize-16bit"]
    H -- "Low contrast / dim" --> J["Try --preset low-contrast"]
    H -- "Very large (>250 px radius)" --> K["Try --preset large-markers\nor --layers 5 / 6"]
    H -- "Small (<16 px diameter)" --> L["Move closer or print\na larger target"]
```

---

## Step-by-Step Diagnosis with `--debug-dir`

Run `cctag detect` on the problem photo with `--all` (include non-reliable candidates) and `--debug-dir`:

```bash
cctag detect -i problem.jpg --all --debug-dir ./debug
```

You get two files inside `./debug/`:

1. **`problem_debug_overlay.png`** — green ellipses are `Reliable`, orange ellipses are localized candidates (`Unidentified`, `NoSelectedCuts`, or `Rejected`).
2. **`problem_debug.json`** — inspect `luma_*`, `counts`, and `hints`:

```json
{
  "image": "problem.jpg",
  "width": 1920,
  "height": 1440,
  "is_16bit_source": false,
  "normalized_16bit": false,
  "luma_min": 42,
  "luma_max": 118,
  "luma_mean": 79.3,
  "luma_contrast_range": 76,
  "n_crowns": 3,
  "do_identification": true,
  "counts": {
    "total": 2,
    "reliable": 0,
    "unidentified": 2,
    "no_selected_cuts": 0,
    "rejected": 0,
    "other": 0
  },
  "hints": [
    "Low image contrast detected — try `--preset low-contrast`."
  ],
  "markers": [
    {
      "id": null,
      "center": { "x": 642.1, "y": 418.7 },
      "ellipses": [ ... ],
      "homography": [ ... ],
      "pyramid_level": 0,
      "scale": 1.0,
      "quality": 0.42,
      "status": "Unidentified"
    }
  ]
}
```

How to read `counts`:

- **`total == 0`**: Canny or voting never found concentric rings → check contrast (`--preset low-contrast`), 16-bit normalization (`--normalize-16bit`), or marker scale (`--layers 5` / `6`).
- **`unidentified > 0` or `no_selected_cuts > 0`**: Geometry was found, identification failed → verify `-n 3` vs `-n 4`, check the white guard margin around the outer ring, and reduce glare/reflections.
- **`rejected > 0`**: Failed geometric quality checks → perspective too extreme (`a/b > 8.0`) or marker too small (`< 50 px` outer perimeter).

---

## 8 Most Common Pitfalls & Instant Fixes

| Symptom | Likely Cause | Fix |
| :--- | :--- | :--- |
| **OpenCV works poorly / zero tags on colored targets** | Passed an OpenCV `BGR` array as default `RGB` | Pass `color_order="bgr"` in `cctag.detect(frame, color_order="bgr")` and `markers.draw(frame, color_order="bgr")`. |
| **Printed PDF scale is slightly wrong** | Printer applied *"Fit to page"* / *"Shrink to fit"* | Re-print at **100% / Actual Size** and check the **50 mm ruler** on every page with a physical ruler. |
| **16-bit TIFF appears solid black / zero detections** | 12-bit sensor data truncated by standard 8-bit conversion | Pass `--normalize-16bit` in CLI (or min/max scale to `uint8` in Python before `cctag.detect`). |
| **Close-up marker fills the frame and is ignored** | Outer radius exceeds 4-layer pyramid search range | Try `--preset large-markers` or `--layers 5` / `--layers 6`. |
| **Marker localized in orange, never `Reliable`** | Wrong crown count, missing white margin, or heavy glare | Check `-n 3` vs `-n 4`, ensure a clear white border ≥ 20–30% of outer radius, and print on **matte** paper. |
| **CLI prints progress bar into my piped JSON/CSV** | Rarely happens — progress bar auto-hides on pipes | Already handled by `indicatif` (`stderr` TTY-only). Use `-o results.csv` or `-q/--quiet` if running inside wrappers that merge stderr into stdout. |
| **Out of memory (OOM) on 24–60 MP batches** | Too many images decoded in parallel | Lower concurrency with `--max-concurrent-images 1` (CLI) or `Params.low_memory(3)` (Python/Rust). |
| **Marker ID off by 1 vs custom code** | Mixing `MarkerBank::identify()` (1-based) and `detect()` (0-based) | Use `detect()` / `identify_zero_based()` consistently — both match `alicevision/CCTag`'s `0..31` / `0..127` printed IDs. |

---

## Frequently Asked Questions (FAQ)

### Are marker IDs 0-based or 1-based?
`cctag` CLI, Python `Marker.id`, and Rust `DetectedMarker::id` all return **0-based IDs** (`0..=31` for 3 crowns, `0..=127` for 4 crowns), matching `alicevision/CCTag`'s `CCTag::id()` and printable target filenames (`0000`–`0031`). Only the low-level `MarkerBank::identify()` method retains the legacy 1-based convention (`1..=32`) for parity with C++ `CCTagMarkersBank::identify()`.

### Is `cctag-rs` deterministic across threads?
**Yes — bit-for-bit.** Output is identical across sequential (`-j 1`), multi-threaded (`-j N`, `-j 0`), and batch runs thanks to ordered reduction in voting (S3) and a local seeded `Pcg32` PRNG (S4–S6).

### What is the minimum supported Rust version (MSRV)?
**Rust `1.85`** across the workspace (`cctag-core`, `cctag-cli`, `cctag-py`, `cctag-c`, `cctag-wasm`), checked in CI.

### Why is there no GPU backend or built-in 6-DoF pose estimation?
- **CPU-only:** keeping the core 100% pure Rust with zero CUDA/OpenCV dependencies makes installation instant and portable across Linux, macOS, Windows, ARM, C, Python, and WebAssembly.
- **No built-in 6-DoF pose (PnP):** `cctag-rs` focuses strictly on high-accuracy 2D detection, sub-pixel ellipses, homographies, and IDs. Use your photogrammetry suite (Metashape, Meshroom, COLMAP) or your own camera solver for 3D pose.

### How can I speed up live video / webcam detection?
1. Reuse a single **`Detector`** instance instead of calling the module-level `detect()` every frame.
2. Process at **`640×480`** (or lower resolution) where CPU detection runs smoothly in real time.
3. Reduce pyramid layers if all markers are small-to-medium (`Params::three_crowns().with_layers(2)` or `3`).

### What license is `cctag-rs` distributed under?
**Mozilla Public License 2.0 (MPL-2.0)**, matching upstream `alicevision/CCTag`. See the repository `LICENSE` and `NOTICE` files for full attribution.
