# Photogrammetry Workflows

This guide focuses on **printing calibrated targets**, **exporting detections to Metashape, Meshroom, or COLMAP**, and running a **reproducible 24 MP benchmark**. If you are running your first survey end to end, start with the **[First Photogrammetry Survey Tutorial](../tutorials/first-survey.md)** instead.

---

## 1. Printing Calibrated PDF Marker Sheets

Generate a multi-page vector PDF 1.4 sheet with crop marks, `#id` labels, and a **50 mm verification ruler** on every page:

=== "CLI"

    ```bash
    # All 32 3-crown targets on A4 paper (70 mm outer diameter)
    cctag generate -n 3 --ids 0..=31 --format pdf --paper a4 --radius-mm 35 --margin-mm 12 --out ./sheets

    # Larger A3 sheet for long-range drone/architectural surveys (120 mm diameter)
    cctag generate -n 3 --ids 0..=15 --format pdf --paper a3 --radius-mm 60 --margin-mm 18 --out ./sheets
    ```

=== "Python"

    ```python
    from pathlib import Path
    import cctag

    pdf_bytes = cctag.generate_pdf_sheet(
        ids=list(range(32)),
        crowns=3,
        paper="a4",
        outer_radius_mm=35.0,
        cell_margin_mm=12.0,
        show_ruler=True,
        crop_marks=True,
    )
    Path("cctag3_a4_sheet.pdf").write_bytes(pdf_bytes)
    ```

### Print Verification Checklist

1. Set print scaling to **100% / Actual Size** — disable "Fit to Printable Area" or "Shrink to Fit".
2. Use **matte paper or rigid dibond/foam board** to avoid specular glare under sunlight or flashes.
3. Measure the printed **`Verify print scale: 50 mm`** bar with a caliper or metal ruler along both horizontal and vertical directions if available.
4. Keep the full white guard margin intact when cutting along the crop marks.

---

## 2. Field Capture Guidelines

| Factor | Recommendation | Why It Matters |
| :--- | :--- | :--- |
| **Apparent outer diameter** | **`40–250 px`** (3 crowns)<br />*Add ~30–40% for 4 crowns* | Absolute minimum perimeter is `50 px` (`~16 px` diameter). Below `40 px`, inner crowns blur together; above `~250 px` radius on 24 MP, increase `--layers` to `5`. |
| **White guard margin** | **≥ 20–30%** of outer radius | Gives the `9×9` Canny filter and S7 radial cuts a clean, high-contrast outer background. |
| **Oblique viewing angle** | Prefer **≤ 60°** (`a / b ≤ 2.0`) | Detection works up to `a / b ≤ 8.0` (`~82°`), but moderate angles yield the tightest sub-pixel center accuracy for bundle adjustment. |
| **Image edges & occlusion** | Keep targets inside the frame | Edge-clipped markers (like `#16` in `fixtures/golden/01.png`) are often still detected, though center error can rise from `< 0.05 px` to `~0.3–0.4 px`. |
| **Lighting & exposure** | Even, diffuse light; avoid clipped highlights | Detection runs on 8-bit luminance (`u8`). For 12-/14-bit scientific TIFF/PNG files, pass `--normalize-16bit`. |

---

## 3. Exporting to Photogrammetry Software

!!! note "Coordinate convention"
    All exports report pixel coordinates `(x, y)` with origin `(0, 0)` at the **top-left pixel center** (OpenCV convention) and **0-based marker IDs** (`0..=31` for 3 crowns, `0..=127` for 4 crowns). Remember that `cctag-rs` provides 2D detections and homographies only — your photogrammetry tool performs camera calibration, triangulation, and bundle adjustment.

### Agisoft Metashape (`--format metashape`)

1. Run batch detection and export Metashape CSV:

    ```bash
    cctag detect -i ./survey_24mp --recursive -j 0 --max-concurrent-images 2 \
      --format metashape -o metashape_targets.csv
    ```

    Generated header:
    ```csv
    image,marker_id,x_px,y_px,status,quality
    ```

2. In Metashape, open **Tools → Markers → Import Markers…** (or run a short Metashape Python API script) to match `image` filenames and create 2D projections for each `marker_id` using `(x_px, y_px)`.
3. Filter by `status == Reliable` (the default CLI behavior already keeps only `Reliable` unless `--all` is passed) and verify tie-point reprojection errors after **Optimize Cameras**.

### AliceVision / Meshroom (`--format meshroom`)

1. Export structured Meshroom JSON:

    ```bash
    cctag detect -i ./survey_24mp --recursive -j 0 --max-concurrent-images 2 \
      --format meshroom -o meshroom_cctag.json
    ```

    Generated structure:
    ```json
    {
      "format": "meshroom",
      "images": [
        {
          "image": "./survey_24mp/IMG_0001.jpg",
          "observations": [
            {
              "marker_id": 0,
              "status": "Reliable",
              "x": 946.44,
              "y": 1079.37,
              "outer_ellipse": { "a": 42.1, "b": 39.8, "angle_rad": 0.14 },
              "quality": 1.574
            }
          ]
        }
      ]
    }
    ```

2. Map each image entry to the corresponding Meshroom `View` filename and ingest the `marker_id`, sub-pixel `(x, y)`, and `outer_ellipse` parameters into your Meshroom CCTag/constraint node or custom SfM importer.
3. Because `cctag-rs` matches `alicevision/CCTag`'s 0-based IDs (`0..=31` / `0..=127`), marker indices align directly with upstream AliceVision printable sheets.

### COLMAP (`--format colmap`)

1. Export COLMAP-friendly 2D observation sections:

    ```bash
    cctag detect -i ./survey_24mp --recursive -j 0 --max-concurrent-images 2 \
      --format colmap -o colmap_observations.txt
    ```

    Generated format:
    ```text
    # cctag COLMAP 2D observations export
    # Coordinates: pixel coordinates (x y) with origin at top-left of the image
    # Marker IDs: 0-based CCTag ID (-1 when unidentified)
    # Sections: '# <image_path>' followed by '<x_px> <y_px> <marker_id>' lines
    # ./survey_24mp/IMG_0001.jpg
    946.440000 1079.370000 0
    ```

2. Parse each `# <image_path>` section into your COLMAP database (`images` / `keypoints` tables) or match cross-view observations sharing the same `marker_id` (`>= 0`) for constrained triangulation or scale-bar checks.

---

## 4. Reproducible 24 MP Benchmark Protocol

To measure wall time and peak RSS memory on your own hardware:

!!! tip "Automated A/B & Scaling Benchmarks"
    For automated HTML/CSV/JSON/Markdown reports, pure in-memory Python timings (`--in-process`), `1080p`/`12 MP`/`24 MP` scaling suites, or side-by-side comparisons against C++ `./detection`, see **[Benchmarking & Comparing with `alicevision/CCTag`](benchmarking.md)**.

### Step 1: Build Release Binary & Benchmark Example

```bash
# Build the CLI in release mode
cargo build --release -p cctag-cli

# Run the synthetic accuracy & timing benchmark example
cargo run --release -p cctag-core --example bench_synthetic
```

### Step 2: Measure Single-Image Scaling & Peak RSS

Use `/usr/bin/time -v` (Linux) or `/usr/bin/time -l` (macOS) on a representative `6016×4000` (24 MP) photo:

```bash
# Sequential baseline (1 thread)
/usr/bin/time -v ./target/release/cctag detect -i sample_24mp.jpg -j 1 --stats

# 4 threads
/usr/bin/time -v ./target/release/cctag detect -i sample_24mp.jpg -j 4 --stats

# Auto (all CPU cores)
/usr/bin/time -v ./target/release/cctag detect -i sample_24mp.jpg -j 0 --stats
```

Look for:

- **`Elapsed (wall clock) time`** (and `elapsed_ms=` printed by `--stats`)
- **`Maximum resident set size (kbytes)`** (peak RSS in KiB; divide by `1024` for MiB)

### Step 3: Measure Bounded-RAM Batch Throughput

```bash
/usr/bin/time -v ./target/release/cctag detect \
  -i ./survey_24mp \
  -j 0 \
  --max-concurrent-images 2 \
  --format json \
  -o /tmp/bench_out.json \
  --stats
```

### Optimization Speedups (ADR-0040..0042, `cctag --release`, median of 3 runs)

| Fixture (`1920×1440`) | `-j 1` (sequential) | `-j 0` (auto threads) | Output Delta |
| :--- | :---: | :---: | :---: |
| `fixtures/golden/01.png` | `641.4 → 252.6 ms` (**2.54×**, `-60.6%`) | `178.5 → 109.5 ms` (**1.63×**, `-38.7%`) | `0.000000 px` (byte-identical JSON) |
| `fixtures/golden/02.png` | `660.1 → 268.1 ms` (**2.46×**, `-59.4%`) | `182.7 → 122.7 ms` (**1.49×**, `-32.8%`) | `0.000000 px` (byte-identical JSON) |

### Reference 24 MP Measurements (12-thread CPU, `6016×4000` — *pre-ADR-0040..0042 baseline*)

| Configuration | Wall Time / Throughput | Peak RSS |
| :--- | :---: | :---: |
| Single 24 MP (`-j 1`) | `~7.06 s` | `~759 MiB` |
| Single 24 MP (`-j 4`) | `~2.73 s` (`2.59×`) | `~737 MiB` |
| Single 24 MP (`-j 0`) | `~2.10 s` (`3.37×`) | `~760 MiB` |
| Batch 24 MP (`-j 0 --max-concurrent-images 2`) | `~1.45 s/image` (`~5×`) | `~2.45 GiB` |
