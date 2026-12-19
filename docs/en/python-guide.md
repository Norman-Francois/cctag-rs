# Python Guide (`cctag-rs` / `import cctag`)

The Python package **`cctag-rs`** wraps `cctag-core` via PyO3 + `rust-numpy` (`abi3`, Python `3.9+`) with full PEP 561 type stubs (`_cctag.pyi`). The Python **GIL is released** during detection and batch execution, so Rayon uses all CPU cores natively.

```bash
pip install cctag-rs
pip install "cctag-rs[pandas,polars,pillow]"   # optional DataFrame / Pillow extras
```

---

## 1. Quick Start & Accepted Input Types

`cctag.detect()` and `Detector.detect()` accept any `ImageSource`:

- **File path**: `str` or `os.PathLike[str]` (PNG, JPEG, TIFF, BMP)
- **Encoded bytes in memory**: `bytes`, `bytearray`, or `io.BytesIO` *(decoded in Rust — Pillow not required!)*
- **NumPy array**: `np.ndarray` of dtype `uint8`, shape `(H, W)` or `(H, W, 3)` / `(H, W, 4)`
- **OpenCV BGR frame**: pass `color_order="bgr"` (zero Python-side channel copy)
- **PIL / Pillow image**: accepted via duck-typing (`PILImageLike` protocol)

```python
import io
from pathlib import Path
import cctag

# 1. File path
res = cctag.detect(Path("photo.png"), reliable_only=True)

# 2. Encoded bytes / BytesIO (e.g., from HTTP upload or S3)
raw_bytes = Path("photo.png").read_bytes()
res = cctag.detect(raw_bytes)
res = cctag.detect(bytearray(raw_bytes))
res = cctag.detect(io.BytesIO(raw_bytes))

# 3. NumPy grayscale or RGB array
target = cctag.generate(marker_id=0, crowns=3, size=512)
res = cctag.detect(target, crowns=3)

# 4. OpenCV BGR frame (cv2.imread / cv2.VideoCapture)
# import cv2
# frame_bgr = cv2.imread("photo.jpg")
# res = cctag.detect(frame_bgr, color_order="bgr", crowns=3, threads=4)

# 5. PIL Image (no Pillow dependency inside cctag-rs itself)
# from PIL import Image
# res = cctag.detect(Image.open("photo.jpg"))
```

---

## 2. Reusable `Detector` & `Params` Presets

When processing multiple images or video frames, construct a `Detector` once so `Params` validation and `MarkerBank` loading happen only once:

```python
import cctag

# Built-in presets
p_default = cctag.Params.three_crowns()            # 3 crowns (0..=31)
p_four = cctag.Params.four_crowns()                # 4 crowns (0..=127)
p_low = cctag.Params.for_low_contrast(n_crowns=3)  # lowered Canny & vote thresholds
p_big = cctag.Params.for_large_markers(n_crowns=3) # 5 pyramid layers
p_mem = cctag.Params.low_memory(n_crowns=3)        # max_concurrent_images = 1
p_loc = cctag.Params.localize_only(n_crowns=3)     # do_identification = False

# Serialize / reload configs as JSON
json_str = p_low.to_json(indent=2)
reloaded = cctag.Params.from_json(json_str)
reloaded.num_threads = 4
reloaded.validate()

# Reuse the detector across frames
detector = cctag.Detector(params=reloaded)
res = detector.detect(target, reliable_only=True)
```

You can also pass a custom marker bank via `cctag.MarkerBank.from_file("bank.txt")` or `cctag.MarkerBank.from_text(...)` to `Detector(params=..., bank=bank)`.

---

## 3. Resilient Batching & Streaming (`detect_batch` & `iter_detect_batch`)

Use `on_error="skip"` when scanning messy real-world folders so a single missing or corrupted file produces an empty `DetectionResult(())` instead of aborting the whole run. (Invalid `on_error` values raise `ValueError` eagerly.)

### `detect_batch` (returns a `list[DetectionResult]`)

```python
from pathlib import Path
import cctag

paths = sorted(Path("./survey").glob("*.jpg"))
results = cctag.detect_batch(
    paths,
    crowns=3,
    threads=0,          # auto: all CPU cores
    max_concurrent=2,   # bound peak RAM
    reliable_only=True,
    on_error="skip",    # "raise" (default) or "skip"
)

for path, res in zip(paths, results):
    print(f"{path.name}: {len(res)} reliable marker(s)")
```

### `iter_detect_batch` (bounded-RAM lazy streaming + `tqdm`)

`iter_detect_batch` yields one `DetectionResult` per input item in order, processing images in parallel chunks of size `max_concurrent_images`:

```python
from pathlib import Path
from tqdm import tqdm
import cctag

paths = sorted(Path("./survey_24mp").glob("*.jpg"))
detector = cctag.Detector(cctag.Params.low_memory(3))

for path, res in tqdm(
    zip(paths, detector.iter_detect_batch(paths, reliable_only=True, on_error="skip")),
    total=len(paths),
    desc="Detecting CCTags",
):
    if res:
        print(path.name, res.ids())
```

---

## 4. `DetectionResult`, Harmonized Exports & Jupyter View

`DetectionResult` behaves like an immutable sequence of `Marker` objects with convenient export helpers:

```python
res.reliable              # DetectionResult containing only Status.Reliable markers
res.by_id(0)              # First reliable Marker with ID 0 (or None)
res.to_dict_by_id()       # {id: Marker}
res.ids()                 # list[int | None]
res.centers()             # np.ndarray float32 of shape (N, 2)
res.to_json(indent=2)     # JSON string compatible with cctag-cli
res.to_csv("out.csv")     # Writes CSV (returns text if path is omitted)
df_pd = res.to_pandas()   # Requires cctag-rs[pandas]
df_pl = res.to_polars()   # Requires cctag-rs[polars]
```

### Harmonized Column Schemas

| Method | Exact Columns |
| :--- | :--- |
| `to_csv()` | `id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale` |
| `to_pandas()` | `id,status,is_reliable,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale` |
| `to_polars()` | `id,status,is_reliable,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale` |

Empty `DetectionResult(())` values still return DataFrames with these exact column names.

### Jupyter HTML Display

Returning a `DetectionResult` at the end of a Jupyter cell automatically renders a clean HTML summary table with columns **ID**, **Center (x, y)**, **Quality**, **Level**, and **Status** (or `DetectionResult (0 markers)` when empty).

---

## 5. Visual Overlays & Printable Target Generation

### `draw_overlay` and `OverlayStyle`

```python
import cctag

style = cctag.OverlayStyle(
    reliable_color=(0, 255, 0),
    unidentified_color=(255, 165, 0),
    cross_color=(255, 40, 40),
    label_color=(255, 230, 0),
    draw_ellipses=True,
    draw_center_cross=True,
    draw_id_label=True,
    ellipse_samples=128,
)

# Works on paths, bytes/BytesIO, NumPy arrays, or PIL images
annotated_rgb = cctag.draw_overlay(target, res, style=style, color_order="rgb")
# Shortcut method on DetectionResult:
annotated_rgb = res.draw(target, style=style)

# For OpenCV display (cv2.imshow / cv2.imwrite), keep BGR order end-to-end:
# annotated_bgr = cctag.draw_overlay(frame_bgr, res, color_order="bgr")
```

### Generating PNG, SVG, and PDF Calibration Sheets

```python
from pathlib import Path
import cctag

# 1. Oversampled grayscale NumPy array (8x8 supersampling)
img = cctag.generate(marker_id=5, crowns=3, size=600, margin_ratio=0.15, add_cross=False)

# 2. Vector SVG string in millimeters
svg_str = cctag.generate_svg(
    marker_id=5,
    crowns=3,
    outer_radius_mm=50.0,
    margin_mm=15.0,
    show_id_label=True,
    add_cross=True,
)
Path("cctag3_0005.svg").write_text(svg_str, encoding="utf-8")

# 3. Multi-page PDF 1.4 printable sheet (bytes) with 50 mm verification ruler
pdf_bytes = cctag.generate_pdf_sheet(
    ids=list(range(32)),
    crowns=3,
    paper="a4",           # "a4", "letter", or "a3"
    outer_radius_mm=35.0,
    cell_margin_mm=12.0,
    page_margin_mm=12.0,
    show_id_label=True,
    add_cross=False,
    crop_marks=True,
    show_ruler=True,
)
Path("cctag3_a4_sheet.pdf").write_bytes(pdf_bytes)
```

---

## 6. Exception Hierarchy

All domain errors inherit from `cctag.CctagError` (except invalid `on_error` strings, which raise standard `ValueError`, and core I/O errors, which map to `OSError` / `IOError`):

```text
Exception
└── cctag.CctagError
    ├── cctag.InvalidParamsError   # Params validation failure (e.g. n_crowns=5, num_threads=0)
    ├── cctag.InvalidImageError    # Empty/corrupt image, unsupported dtype/ndim, bad color_order
    └── cctag.BankError            # Invalid/empty marker bank or out-of-range marker ID
```

---

## 7. Static Typing (`mypy --strict`)

`cctag-rs` ships a `py.typed` marker and complete PEP 561 stubs in `cctag/_cctag.pyi`. Your downstream project can type-check strictly:

```bash
mypy --strict your_script.py
```

Runnable example scripts are included in [`crates/cctag-py/examples/`](https://github.com/Norman-Francois/cctag-rs/tree/master/crates/cctag-py/examples):

- [`webcam_opencv.py`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-py/examples/webcam_opencv.py) — live OpenCV BGR webcam loop with FPS readout and overlay
- [`batch_photogrammetry.py`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-py/examples/batch_photogrammetry.py) — folder scan with `iter_detect_batch(..., on_error="skip")` and CSV/Pandas export
