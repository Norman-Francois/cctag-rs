# User Guide & CLI Manual (`cctag`)

This guide is intended for **technicians, photogrammetrists, field operators**, and **power users** who want to detect and use CCTag markers from the command line, whether on a single image or on an entire survey of hundreds of high-resolution photos.

---

## 1. Understanding CCTag Markers

A CCTag marker is a fiducial target made of **`N` concentric black-and-white circular crowns** (`2N` boundary circles in total) surrounded by a black outer ring.

```text
  Black outer crown (reference edge: radius r_out)
    └── Alternating white / black / ... toward the center (white center disk)
```

| Type | `-n` / `n_crowns` | Number of circles (`2N`) | Valid IDs | Recommended uses |
| :--- | :---: | :---: | :---: | :--- |
| **3 crowns** | `3` (default) | 6 ellipses | **`0` to `31`** (32 markers) | Standard photogrammetry, medium to small targets, maximum tolerance to blur and distance |
| **4 crowns** | `4` | 8 ellipses | **`0` to `127`** (128 markers) | Large sites requiring > 32 distinct targets, provided there are enough pixels per target |

### ID convention (`0-based`)

`cctag` uses the **0-based** convention (`0..31` for 3 crowns, `0..127` for 4 crowns), matching the official `./detection` binary from `alicevision/CCTag`, its regression suite, and the printable files `markersToPrint/0000.pdf` through `0031.pdf` ([ADR-0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md)).

> [!NOTE]
> If you call the low-level Rust method `MarkerBank::identify()` directly on a ratio vector, it returns **1-based** IDs (`1..32`) just like C++ `CCTagMarkersBank::identify()`. The entire detection pipeline (`cctag` CLI and `cctag_core::detect`) returns **0-based** IDs (`0..31`).

---

## 2. Field & Photogrammetry Best Practices

CCTag robustness depends on the visibility of all `2N` concentric contours:

1. **Apparent marker size in the image**:
   - **Absolute technical minimum**: outer perimeter ≥ `50 px` (about `16 px` diameter), below which the historical `REAL_SIZE_REJECTION` filter always rejects the candidate.
   - **Recommended for photogrammetry (3 crowns)**: outer diameter of **`40` to `200 px`** in the image (perimeter `125` to `630 px`). Beyond `~350 px` radius, you often need to increase `--layers` (default `4`, suitable up to `~200–250 px` radius on 24 MP).
   - **For 4 crowns**: allow roughly 30–40% more diameter in pixels so the inner crowns remain resolved after Canny smoothing.
2. **Perspective and tilt**:
   - The algorithm accepts semi-axis ratios up to `a / b <= 8.0` (theoretical tilt up to ~82°), but for metric accuracy in *bundle adjustment*, prefer viewing angles **≤ 60°** (`a / b <= 2.0`).
3. **Quiet zone (white margin)**:
   - Keep a clear white border around the black outer crown of at least **20–30% of the outer radius** so the Canny operator (`9×9` kernel) and identification cuts have a clean background.
4. **Image borders and occlusions**:
   - A marker slightly clipped at the border (e.g. `id=16` at `x ≈ 15 px` in `01.png`) often remains detectable, but its center accuracy can degrade to `~0.3–0.4 px` instead of `< 0.05 px`. For metrology, avoid targets touching the frame.
5. **Exposure**:
   - Avoid blown highlights / crushed blacks on the target (matte stock recommended to avoid specular reflections). Detection runs on 8-bit grayscale (`u8` luminance).

---

## 3. Full CLI Reference (`cctag`)

### General syntax

```bash
cctag -i <INPUT>... [OPTIONS]
```

### Supported image formats

Loaded via the `image` crate: **PNG** (`.png`), **JPEG** (`.jpg`, `.jpeg`), **BMP** (`.bmp`), **TIFF** (`.tif`, `.tiff`) — case-insensitive extensions.

### Options table

| Option | Alias | Default | Detailed description |
| :--- | :--- | :--- | :--- |
| `-i, --input <PATH>...` | — | *(required)* | One or more image files and/or directories. A single file runs in single-image mode (v0.1 compatible). Otherwise, **batch** mode sorted lexicographically. |
| `-n, --n-crowns <N>` | — | `3` | Marker type: `3` or `4` crowns. |
| `--bank <FILE>` | — | *(built-in bank)* | Text file of custom signatures (one signature per line, space-separated floats). |
| `-j, --jobs <N>` | `--threads` | *(auto = all cores)* | CPU thread count: `0` = automatic (all cores), `1` = strictly sequential, `N >= 2` = pool of `N` threads. |
| `--max-concurrent-images <K>` | `--concurrent-images` | `2` | In batch mode, maximum number of images decoded and processed simultaneously (`>= 1`). Dramatically reduces peak RAM on high-resolution photos. |
| `--layers <N>` | — | `4` | Number of multi-resolution pyramid levels built and processed (sets both `number_of_multires_layers` and `number_of_processed_multires_layers`). |
| `--recursive` | — | `false` | Recursively traverses subdirectories when an `-i` input is a directory. |
| `--json` | — | `false` | Writes structured JSON output to `stdout`. |
| `--csv` | — | `false` | Writes CSV output (`image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`). |
| `--overlay <PATH>` | — | *(none)* | Single mode: annotated color output file (ellipses, center cross, ID). Batch mode: directory receiving `<name>_overlay.png`. |
| `--all` | — | `false` | Also includes unreliable detections (`Unidentified`, `NoSelectedCuts`, `Rejected`). Useful for diagnostics. |
| `--stats` | — | `false` | Prints an execution summary to `stderr` (`images`, `ok`, `reliable`, wall time `elapsed_ms`/`wall_ms`, `threads`). |
| `-h, --help` | — | — | Prints concise help. |

---

## 4. Practical Recipes

### Detect on a single photo and generate a visual check

```bash
./target/release/cctag -i photo.jpg --overlay check.png --stats
```

All detected ellipses (`6` per 3-crown marker) are drawn in green on `check.png`.

### Process a full 24 MP survey directory

```bash
./target/release/cctag \
  -i /data/survey_photos \
  -n 3 \
  -j 0 \
  --max-concurrent-images 2 \
  --overlay /tmp/overlays \
  --stats \
  --json > survey.json
```

- File order in `survey.json` is **always deterministic** (sorted by path), even with `-j 0`.
- On a 12-core / 16 GB RAM CPU with `6016×4000` photos, this batch runs at **~1.45 s/image** with a peak RAM of **~2.45 GiB**.

### Process multiple directories or files recursively

```bash
./target/release/cctag -i ./batch_a ./batch_b --recursive --json > all.json
```

### Export directly to CSV for spreadsheets / photogrammetry

```bash
./target/release/cctag -i ./survey_photos -j 0 --csv > targets.csv
```

Generated header: `image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`.

### Generate printable targets (SVG in millimeters or PNG)

```bash
# All 32 3-crown SVG targets (50 mm radius, 15 mm margin) with centered gray cross
./target/release/cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --margin-mm 15 --add-cross --out ./targets_svg

# Subset as high-resolution PNG (512×512 px)
./target/release/cctag generate -n 3 --ids 0..=5 --format png --size-px 512 --out ./targets_png
```

Available options for `cctag generate`: `--n-crowns` (`3` or `4`), `--ids` (`all`, `0,5,12`, or `0..=5`), `--format` (`svg` or `png`), `--radius-mm` / `--margin-mm` / `--no-label` (SVG), `--size-px` / `--margin-ratio` (PNG), `--add-cross` (adds a small gray cross centered in the white disk, equivalent to `alicevision/CCTag`'s `--addCross`, without affecting detection), and `--out`.

### Use a custom bank

```bash
./target/release/cctag -i target.png --bank my_bank.txt --json
```

Expected format for `my_bank.txt` (1 marker per line, `2N - 1` strictly decreasing ratios from inside to outside):

```text
2.000000 1.666667 1.428571 1.250000 1.111111
2.222222 1.666667 1.428571 1.250000 1.111111
```

### Diagnose a missed marker

```bash
./target/release/cctag -i difficult_photo.jpg --all --overlay debug.png --json
```

- If the marker appears with `"status": "Unidentified"`, its geometry was detected but the inner crown contrast/sharpness or identification parameters were insufficient.
- If it does not appear even with `--all`, it was filtered out earlier (too small `< 50 px` perimeter, too large for `--layers 4`, clipped contour, or too blurry for Canny). Try `--layers 5` for very large markers close to the camera.

---

## 5. Output Formats

### Text output (without `--json`)

Single-file mode:

```text
id=Some(0) status=Reliable center=(884.71, 812.05) quality=1.420
id=Some(15) status=Reliable center=(932.15, 963.59) quality=1.312
```

Batch mode:

```text
/data/survey/photo_01.jpg (8 markers, 2086.4ms)
  id=Some(0) status=Reliable center=(946.44, 1079.37) quality=1.574
  ...
```

### JSON output — Single-file mode (`[DetectedMarker]`)

```json
[
  {
    "id": 0,
    "center": { "x": 884.71, "y": 812.05 },
    "ellipses": [
      { "center": { "x": 884.70, "y": 812.05 }, "a": 24.6, "b": 22.1, "angle": 0.41 },
      "..."
    ],
    "homography": [0.02, 0.001, -17.8, ...],
    "pyramid_level": 1,
    "scale": 2.0,
    "quality": 1.42,
    "status": "Reliable"
  }
]
```

### JSON output — Batch mode (`[BatchFileResult]`)

```json
[
  {
    "path": "/data/survey/photo_01.jpg",
    "markers": [ "..." ],
    "elapsed_ms": 2086.4
  },
  {
    "path": "/data/survey/corrupted.jpg",
    "error": "image decode error..."
  }
]
```

*(In batch mode, an unreadable image does not abort the rest of the batch: its entry contains `error` instead of `markers`.)*

### Field and status details

| Field | Meaning |
| :--- | :--- |
| `id` | `0..31` (3 crowns) or `0..127` (4 crowns), or `null` if unidentified (`--all`). |
| `center` | Subpixel coordinates `(x, y)` in the original image frame (origin `(0, 0)` at the center of the top-left pixel, OpenCV convention). |
| `ellipses` | The `2N` detected concentric ellipses, **from innermost to outermost** (`ellipses.last()` is the outer ellipse). `a >= b > 0`, `angle ∈ (-π/2, π/2]` in radians. |
| `homography` | `3×3` matrix **image → marker plane** (row-major). Maps the outer ellipse to the unit circle `x² + y² = 1` and `center` to `(0, 0)`. |
| `pyramid_level` / `scale` | Pyramid level (`0` = full resolution) and scale factor `2^pyramid_level` where the target was initially extracted. |
| `quality` | Quality score derived from the normalized optimization residual (higher = better; used during multi-scale deduplication). |
| `status` | `Reliable` (valid), `Unidentified` (localized but Orazio score ≤ `min_ident_proba`), `NoSelectedCuts` / `Rejected` (rejected geometrically or during optimization). |

---

## 6. CPU / RAM Sizing (Avoiding PC Freezes)

On large images (24 MP+), RAM usage depends directly on how many images are decoded concurrently (`--max-concurrent-images`), not just the thread count (`-j`): threads share work *within* each image.

| Image resolution | Peak RAM for 1 image | 8 GB RAM machine | 16 GB RAM machine | 32+ GB RAM machine |
| :--- | :---: | :--- | :--- | :--- |
| **1080p / 2 MP** | `~80–120 MiB` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 8` | `-j 0 --max-concurrent-images 12` |
| **12 MP** | `~380 MiB` | `-j 0 --max-concurrent-images 2` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 6` |
| **24 MP (`6016×4000`)** | **`~760 MiB`** *(measured)* | `-j 0 --max-concurrent-images 1` *(~800 MiB)* | **`-j 0 --max-concurrent-images 2`** *(default, measured `~2.45 GiB`)* | `-j 0 --max-concurrent-images 4` |
| **48–60 MP** | `~1.5–2.0 GiB` | `-j 4 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 2` |

> [!TIP]
> Even with `--max-concurrent-images 1`, **all your CPU cores remain utilized** in parallel inside each photo (`S1` pyramid, `S2` Canny, `S3` voting, and `S7` identification). This is the best setting if you have 8 GB of RAM and 24–50 MP photos.

---

## 7. Troubleshooting & FAQ

- **My PC slows down or swaps during a batch of large photos**  
  Lower `--max-concurrent-images 1` (and optionally `-j 4` to leave cores free for the desktop UI).

- **Why does `cctag-rust` differ by `0.2–0.4 px` from `alicevision/CCTag` on some markers?**  
  At full resolution (`L=0`), the original C++ code adds a legacy `+0.5 px` offset (`// todo@Lilian: + 0.5f`) that does not exist at levels `L>0`. We removed it at `L=0` to unify the pixel frame across all levels and reduce real center error by 4× to 12× ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)).

- **Does changing `-j` alter the detected coordinates?**  
  No. Outputs with `-j 1`, `-j 4`, and `-j 0` are **strictly bit-for-bit identical** ([ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md)).

- **A very large marker close to the camera is not detected**  
  By default `--layers` is `4` (max `8×` downsampling). Pass `--layers 5` or `--layers 6`.

- **A very low-contrast marker is not detected**  
  Use the Rust API with lowered Canny thresholds (see the profiles in [parameter-reference.md](parameter-reference.md)).
