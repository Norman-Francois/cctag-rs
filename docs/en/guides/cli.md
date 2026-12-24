# CLI Guide (`cctag`)

The `cctag` command-line tool detects markers in single photos or huge photogrammetry batches, exports directly to **Agisoft Metashape**, **AliceVision/Meshroom**, and **COLMAP**, writes beginner-friendly debug diagnostics, and generates printable **SVG**, **PNG**, and multi-page **PDF** marker sheets.

---

## 1. Subcommands Overview

| Command | Purpose |
| :--- | :--- |
| `cctag detect [OPTIONS]` | Detect CCTag markers in image(s), directory(ies), or a list file. *(Backward-compatible shorthand `cctag -i photo.jpg ...` also works.)* |
| `cctag generate [OPTIONS]` | Generate printable SVG, PNG, or multi-page PDF calibration sheets. |
| `cctag init-config [OPTIONS]` | Emit an editable starter `params.json` configuration from any built-in preset. |
| `cctag completions <SHELL>` | Print shell completions for `bash`, `zsh`, `fish`, or `powershell` (via `clap_complete`). |

Supported input image formats (case-insensitive): **PNG**, **JPEG**, **TIFF**, and **BMP**.

---

## 2. Detecting Markers (`cctag detect` / `cctag -i`)

### Common Examples

```bash
# Shorthand single-image detection with visual overlay and timing summary
cctag -i photo.jpg --overlay preview.png --stats

# Explicit subcommand on a folder (recursive) with bounded RAM
cctag detect -i ./survey_24mp --recursive -j 0 --max-concurrent-images 2 --format csv -o targets.csv

# Read image paths from a text file (ignores empty lines and `#` comments)
cctag detect --from-file images.txt --format json -o results.json

# Pipe image paths from stdin using `-`
find ./survey -name "*.jpg" | sort | cctag detect --from-file - --quiet --format metashape -o targets.csv
```

### Detection Options

| Flag | Alias | Default | Description |
| :--- | :--- | :---: | :--- |
| `-i, --input <PATH>...` | — | — | One or more image files and/or directories. A single file runs single-image mode; multiple files or a directory run **batch mode** (sorted lexicographically). |
| `--from-file <FILE>` | — | — | Reads image paths one per line (blank lines and `#` comments ignored). Use `-` to read from `stdin`. Always runs in batch mode for predictable schemas. |
| `-n, --n-crowns <N>` | — | `3` | Marker family: `3` (`0..=31`) or `4` (`0..=127`). |
| `--preset <NAME>` | — | `default` | Built-in tuning preset: `default`, `low-contrast`, `large-markers`, `low-memory`, or `localize-only`. |
| `--config <FILE>` | — | — | JSON file containing serialized `Params` overrides (generate one with `cctag init-config`). |
| `--bank <FILE>` | — | built-in | Custom marker signature bank file (one space-separated signature per line). |
| `-j, --jobs <N>` | `--threads` | auto | CPU thread count: `0` = all cores, `1` = sequential, `N >= 2` = `N` threads. Output is bit-for-bit identical across all values. |
| `--max-concurrent-images <K>` | `--concurrent-images` | `2` | Maximum images decoded and processed simultaneously in batch mode (`>= 1`). Controls peak RAM. |
| `--layers <N>` | — | `4` | Number of multi-resolution pyramid layers built and processed. |
| `--recursive` | — | `false` | Recursively scan subdirectories when an input is a directory. |
| `--format <FMT>` | — | `text` | Output format: `text`, `json`, `csv`, `metashape`, `meshroom`, or `colmap`. |
| `--json` / `--csv` | — | `false` | Backward-compatible shortcuts for `--format json` / `--format csv`. Conflicting flags return an error. |
| `-o, --output <FILE>` | — | `stdout` | Write text/JSON/CSV/export output to a file instead of `stdout`. |
| `--overlay <PATH>` | — | — | Single mode: output image file. Batch mode: output directory receiving `<name>_overlay.png`. |
| `--all` | — | `false` | Include non-reliable candidates (`Unidentified`, `NoSelectedCuts`, `Rejected`). |
| `--normalize-16bit` | — | `false` | Linearly rescale 16-bit scientific TIFF/PNG images (`Luma16`, `LumaA16`, `Rgb16`, `Rgba16`) by min/max to 8-bit before detection (and overlay rendering). |
| `--debug-dir <DIR>` | — | — | Write per-image diagnostic JSON (dimensions, luminance stats, counts by status, beginner hints) and an overlay PNG showing **all** candidates. |
| `-q, --quiet` | — | `false` | Suppress progress lines and informational messages on `stderr`. |
| `--stats` | — | `false` | Print timing and summary statistics to `stderr`. |

!!! tip "Smart progress display"
    In batch mode, `cctag` prints a live progress line on `stderr` **only** when attached to an interactive terminal (TTY) and neither `--quiet` nor `--stats` is set — so piped stdout/stderr scripts stay completely clean.

---

## 3. Built-in Presets & `init-config`

Start with a preset before tweaking individual parameters:

| Preset | What It Changes | When to Use It |
| :--- | :--- | :--- |
| `default` | Standard `alicevision/CCTag` parameters (`4` layers, `max_concurrent_images = 2`) | Well-exposed photos with medium markers (`40–200 px` diameter). |
| `low-contrast` | `canny_thr_low = 0.005`, `canny_thr_high = 0.02`, `thr_gradient_mag_in_vote = 1200` | Underexposed, hazy, or flat-lit images. |
| `large-markers` | `number_of_multires_layers = 5`, `number_of_processed_multires_layers = 5` | Very large targets close to the camera (`> 250 px` radius). |
| `low-memory` | `max_concurrent_images = 1` | Constrained machines (e.g., 8 GB RAM processing 24–50 MP images). |
| `localize-only` | `do_identification = false` | Geometric localization only (skips Orazio signature identification). |

Dump any preset to an editable JSON file:

```bash
cctag init-config --preset low-contrast -n 4 -o params.json
# Edit params.json, then pass it to detect:
cctag detect -i ./survey --config params.json --format json -o out.json
```

---

## 4. Photogrammetry Output Formats

Pass `--format` to write output ready for your downstream software:

| Format | Extension / Structure | Schema / Details |
| :--- | :--- | :--- |
| `text` | Human-readable | `id=Some(0) status=Reliable center=(x, y) quality=...` |
| `json` | Structured JSON | Single mode: `[DetectedMarker]`. Batch mode: `[{"path", "markers", "elapsed_ms"}]` (or `"error"` on unreadable files without aborting the batch). |
| `csv` | CSV table | `image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level` |
| `metashape` | CSV table | `image,marker_id,x_px,y_px,status,quality` — easy import into Agisoft Metashape |
| `meshroom` | Structured JSON | `{"format": "meshroom", "images": [{"image", "observations": [{"marker_id", "status", "x", "y", "outer_ellipse", "quality"}]}]}` |
| `colmap` | Space-delimited text | Header comments + `# <image_path>` sections with `<x_px> <y_px> <marker_id>` lines (`-1` if unidentified) |

!!! note "CSV `scale` column"
    The CLI CSV header includes `image` as its first column and omits `scale` (`image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`). The Python JSON/CSV/DataFrame helpers also use a flat schema distinct from CLI `--json`. See the [Python Guide](python.md#harmonized-export-schemas-python-vs-cli-wasm) for the exact side-by-side comparison table.

### JSON Marker Field Details

| Field | Meaning |
| :--- | :--- |
| `id` | `0..=31` (3 crowns) or `0..=127` (4 crowns), or `null` if unidentified (`--all`). |
| `center` | Sub-pixel `(x, y)` coordinates in pixels with origin `(0, 0)` at the top-left pixel center (OpenCV convention). |
| `ellipses` | The `2N` detected concentric ellipses ordered **innermost to outermost** (`a >= b > 0`, `angle ∈ (-π/2, π/2]` rad). |
| `homography` | Row-major `3×3` matrix **image → marker plane** (maps the outer ellipse to the unit circle centered at `(0, 0)`). |
| `pyramid_level` / `scale` | Pyramid level (`0` = full resolution) and scale factor `2^pyramid_level` where the target was initially extracted. |
| `quality` | Quality score derived from the optimization residual (higher is better). |
| `status` | `Reliable` (valid), `Unidentified`, `NoSelectedCuts`, or `Rejected`. |

For step-by-step import recipes, see **[Photogrammetry Workflows](photogrammetry-workflows.md)**.

### Exit Codes

| Code | Meaning |
| :---: | :--- |
| `0` | Success (all requested images processed without error). |
| `1` | Fatal error (invalid arguments/config, I/O error, or all batch images failed). |
| `2` | Partial failure in batch mode (some images succeeded, at least one failed). |

### Custom Marker Bank Format (`--bank`)

Provide a whitespace-separated text file with one marker signature per line (`2N - 1` strictly decreasing ratios `r_outer / r_i` from inside to outside):

```text
2.000000 1.666667 1.428571 1.250000 1.111111
2.222222 1.666667 1.428571 1.250000 1.111111
```

---

## 5. Debugging Missed Markers & 16-Bit Scientific Images

### Diagnostic Mode (`--debug-dir`)

When a target fails to appear, run with `--debug-dir ./debug`:

```bash
cctag detect -i difficult.png --debug-dir ./debug --all
```

For each image, `cctag` writes:

1. **`<name>_debug.json`** — image dimensions, 16-bit normalization flag, luminance stats (`min`, `max`, `mean`, `contrast_range`), counts by status (`reliable`, `unidentified`, `no_selected_cuts`, `rejected`), actionable **beginner hints** (e.g., low contrast, tiny or huge target suggestions), and the full **`markers`** array of all detected candidates.
2. **`<name>_debug_overlay.png`** — color overlay drawing **all** detected candidates (reliable in green, unidentified/other in orange).

### 16-Bit Scientific Images (`--normalize-16bit`)

Many industrial and scientific cameras store 12-bit or 14-bit sensor data inside 16-bit TIFF/PNG files. Standard 8-bit truncation (`>> 8`) crushes contrast and makes Canny miss edges. Pass `--normalize-16bit` to apply explicit min/max linear scaling to `[0, 255]` before detection and overlay rendering:

```bash
cctag detect -i sensor_12bit.tiff --normalize-16bit --overlay preview.png --debug-dir ./debug
```

---

## 6. Generating Printable Targets (`cctag generate`)

Generate individual **SVG** files (vector, exact mm), oversampled **PNG** rasters (`8×8` supersampling), or multi-page **PDF** 1.4 calibration sheets with corner crop marks, `#id` labels, and a **50 mm verification ruler** on every page.

```bash
# Single vector SVG markers in millimeters
cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --margin-mm 15 --add-cross --out ./targets_svg

# Oversampled PNG targets for screen tests or synthetic validation
cctag generate -n 3 --ids 0,5,12 --format png --size-px 512 --margin-ratio 0.15 --out ./targets_png

# Multi-page PDF calibration sheet (A4, Letter, or A3) with 50 mm verification ruler
cctag generate -n 3 --ids 0..=31 --format pdf --paper a4 --radius-mm 35 --margin-mm 12 --out ./sheets
```

### Generate Options

| Flag | Default | Formats | Description |
| :--- | :---: | :---: | :--- |
| `-n, --n-crowns <N>` | `3` | All | `3` (`0..=31`) or `4` (`0..=127`). |
| `--ids <SPEC>` | `all` | All | `"0"`, `"0,5,12"`, `"0..=31"`, `"0..8"`, or `"all"`. |
| `-o, --out <DIR>` | `.` | All | Output directory (created automatically if missing). |
| `--format <FMT>` | `svg` | All | `svg`, `png`, or `pdf`. |
| `--paper <SIZE>` | `a4` | `pdf` | Paper size for multi-page sheets: `a4` (`210×297 mm`), `letter` (`215.9×279.4 mm`), or `a3` (`297×420 mm`). |
| `--radius-mm <MM>` | `50.0` (`35.0` PDF) | `svg`, `pdf` | Outer black ring radius in millimeters. |
| `--margin-mm <MM>` | `15.0` (`12.0` PDF) | `svg`, `pdf` | White guard margin around each marker in millimeters. |
| `--size-px <PX>` | `512` | `png` | Square output image size in pixels. |
| `--margin-ratio <R>` | `0.15` | `png` | White guard margin ratio per side (`0.0..0.45`). |
| `--no-label` | `false` | `svg`, `pdf` | Hide the `#id` text label in the margin. |
| `--add-cross` | `false` | All | Add a light-gray centering cross inside the white inner disk (matches upstream `--addCross`). |

!!! tip "Always print PDFs at 100% scale"
    Disable "Fit to page" in your PDF viewer and measure the **50 mm ruler** on the printed sheet with a caliper or ruler before starting a survey.

---

## 7. Shell Completions (`cctag completions`)

`cctag` generates completion scripts via `clap_complete`:

=== "Bash"

    ```bash
    cctag completions bash > ~/.local/share/bash-completion/completions/cctag
    ```

=== "Zsh"

    ```zsh
    cctag completions zsh > ~/.zfunc/_cctag
    # Ensure ~/.zfunc is in your fpath before compinit
    ```

=== "Fish"

    ```fish
    cctag completions fish > ~/.config/fish/completions/cctag.fish
    ```

=== "PowerShell"

    ```powershell
    cctag completions powershell | Out-String | Invoke-Expression
    ```

---

## 8. RAM & CPU Sizing Table

On high-resolution imagery (24 MP+), peak RAM is governed mainly by `--max-concurrent-images` — **not** by `-j`. Even with `--max-concurrent-images 1`, all CPU cores stay busy *inside* each photo (S1 pyramid, S2 Canny, S3 voting, S7 identification).

| Image Resolution | Peak RAM (1 image) | 8 GB RAM Machine | 16 GB RAM Machine | 32+ GB RAM Machine |
| :--- | :---: | :--- | :--- | :--- |
| **1080p / 2 MP** | `~80–120 MiB` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 8` | `-j 0 --max-concurrent-images 12` |
| **12 MP** | `~380 MiB` | `-j 0 --max-concurrent-images 2` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 6` |
| **24 MP (`6016×4000`)** | **`~760 MiB`** *(pre-ADR-0040..0042 baseline)* | `-j 0 --max-concurrent-images 1` *(~800 MiB)* | **`-j 0 --max-concurrent-images 2`** *(default, ~2.45 GiB)* | `-j 0 --max-concurrent-images 4` |
| **48–60 MP** | `~1.5–2.0 GiB` | `-j 4 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 2` |
