# Python Guide (`cctag-rs` / `import cctag`)

The Python package **`cctag-rs`** wraps `cctag-core` via PyO3 + `rust-numpy` (`abi3`, Python `3.9+`) with full PEP 561 type stubs (`_cctag.pyi`). The Python **GIL is released** during detection and batch execution, so Rayon uses all CPU cores natively.

!!! tip "Looking for exact signatures, return types, or exceptions?"
    - **[Python API Reference](../reference/python-api.md)** — auto-generated NumPy-style reference for every exported class, method, property, exception, and type alias.
    - **[Parameters Reference](../reference/parameters.md)** — all 33 `Params` fields, defaults, validation invariants, and presets.
    - **[Python & OpenCV Quickstart](../tutorials/python-opencv.md)** — step-by-step tutorial for newcomers.

!!! note "`v0.1.0` pre-release note"
    If `pip install cctag-rs` is not yet published in your environment, build locally with `maturin develop -m crates/cctag-py/Cargo.toml --release` (see [Getting Started](../tutorials/getting-started.md#3-installing-the-python-package-cctag-rs)).

```bash
pip install cctag-rs
pip install "cctag-rs[pandas,polars,pillow]"   # optional DataFrame / Pillow extras
```

---

## 1. Quick Start & Accepted Input Types

`cctag.detect()` and `Detector.detect()` accept any `ImageSource`:

- **File path**: `str` or `os.PathLike[str]` (PNG, JPEG, TIFF, BMP)
- **Encoded bytes in memory**: `bytes`, `bytearray`, or `io.BytesIO` *(decoded in Rust — Pillow not required!)*
- **NumPy array**: `np.ndarray` of dtype `uint8`, shape `(H, W)` or `(H, W, 1|3|4)`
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

# Keyword arguments, copy, pickle, and JSON round-trip
custom = cctag.Params(n_crowns=3, num_threads=4, max_concurrent_images=2)
custom_copy = custom.copy()
all_fields = custom.to_dict()  # dict of all 33 parameters
json_str = p_low.to_json(indent=2)
reloaded = cctag.Params.from_json(json_str)
reloaded.num_threads = 4
reloaded.validate()
```

`Params` supports `copy.copy()`, `copy.deepcopy()`, and `pickle` serialization (`__getstate__` / `__setstate__`). `Params.from_json()` accepts partial JSON objects (missing fields default) and rejects unknown keys or malformed values with `InvalidParamsError`.

!!! note "`num_threads` in Python vs CLI"
    In Python, pass **`num_threads=None`** (or **`threads=None`**) for automatic multi-threading across all CPU cores, `1` for sequential execution, or `>= 2` for a fixed pool size. Unlike the CLI flag `-j 0`, passing `0` in Python raises `InvalidParamsError`.

```python
# Reuse the detector across frames
detector = cctag.Detector(params=reloaded)
res = detector.detect(target, reliable_only=True)
```

You can also pass a custom marker bank via `cctag.MarkerBank.from_file("bank.txt")` or `cctag.MarkerBank.from_text(...)` to `Detector(params=..., bank=bank)`. Look up or match signatures directly with `bank.signature(index)`, `bank.identify_zero_based(ratios)` (matches `Marker.id`), or `bank.identify(ratios)` (1-based upstream convention). See [`MarkerBank`](../reference/python-api.md#configuration-marker-banks) for details.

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
    threads=None,       # None = auto (all CPU cores); 0 raises InvalidParamsError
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

### Concurrent Calls from Python Threads

Because all heavy calls release the GIL (`py.detach`), you can invoke a shared `Detector` concurrently from a `ThreadPoolExecutor`:

```python
from concurrent.futures import ThreadPoolExecutor

detector = cctag.Detector(cctag.Params(n_crowns=3, num_threads=1))
with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(lambda p: detector.detect(p, reliable_only=True), paths))
```

---

## 4. `DetectionResult`, Geometry & Harmonized Exports

`DetectionResult` behaves like an immutable sequence of `Marker` objects with convenient export helpers:

```python
res.reliable              # DetectionResult containing only Status.Reliable markers
res.by_id(0)              # First matching Marker (prefers Reliable, falls back to any status; or None)
res.to_dict_by_id()       # {id: Marker}
res.ids()                 # list[int | None]
res.centers()             # np.ndarray float32 of shape (N, 2)
res.to_dicts()            # list[dict[str, Any]] (includes (3, 3) homography; outer_* omitted if None)
res.to_json(indent=2)     # Flat JSON array string (differs from nested CLI DetectedMarker JSON)
res.to_csv("out.csv")     # Writes CSV (returns text if path is omitted)
df_pd = res.to_pandas()   # Requires cctag-rs[pandas]
df_pl = res.to_polars()   # Requires cctag-rs[polars]
```

### Harmonized Export Schemas (Python vs. CLI / WASM)

| Surface | Format | Exact Fields / Columns |
| :--- | :--- | :--- |
| `res.to_csv()` | CSV | `id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale` |
| `res.to_pandas()` / `res.to_polars()` | DataFrame | `id,status,is_reliable,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale` |
| `res.to_json()` / `res.to_dicts()` | Flat JSON / dict | `id,x,y,quality,status,is_reliable,pyramid_level,scale,homography` *(9 floats in JSON, `(3, 3)` ndarray in `to_dicts`)*, plus optional `outer_a,outer_b,outer_angle` *(omitted when `outer_ellipse is None`)* |
| `cctag --csv` *(CLI)* | CSV | `image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level` *(adds `image`, omits `scale`)* |
| `cctag --json` / `cctag-wasm` | Nested JSON | Rust `DetectedMarker`: `id,center:{x,y},ellipses:[{center:{x,y},a,b,angle},...],homography[9],pyramid_level,scale,quality,status` |
| `cctag --format metashape/meshroom/colmap` | Photogrammetry | See **[Photogrammetry Workflows](photogrammetry-workflows.md)** |

Empty `DetectionResult(())` values still return DataFrames with these exact column names. Note that **`Params.to_json()`** *is* strictly compatible with `cctag --config params.json` (unlike `DetectionResult.to_json()`).

### Sub-Pixel Geometry & Homography (`Marker`, `Ellipse`, `Status`)

`Status` is a PyO3 enum class (`eq_int`, comparable to `int`, with `Status.Reliable`, `Status.Unidentified`, `Status.NoSelectedCuts`, and `Status.Rejected`).

```python
import numpy as np

m = res.reliable[0]

# Identity, center, and quality
print(m.id, m.center, m.x, m.y, m.quality, m.pyramid_level, m.scale, m.status)

# Homography image -> normalized marker plane (outer ellipse = unit circle at (0, 0))
H = m.homography                         # float32 np.ndarray (3, 3)
corners = m.quad_corners()               # float32 np.ndarray (4, 2): corners of [-1, 1]^2
bbox = m.bbox                            # (xmin, ymin, xmax, ymax) or None

# Single-point and vectorized (N, 2) projections
pt_plane = m.image_to_plane(m.x, m.y)
pt_img = m.plane_to_image(0.0, 0.0)
pts = np.array([[m.x, m.y]], dtype=np.float32)
pts_plane = m.image_to_plane_many(pts)   # float32 np.ndarray (N, 2)
pts_back = m.plane_to_image_many(pts_plane)

# Concentric ellipses (ordered innermost to outermost)
inner = m.inner_ellipse
outer = m.outer_ellipse
if outer is not None:
    print(outer.center, outer.a, outer.b, outer.angle, outer.area, outer.eccentricity, outer.bbox)
    contour = outer.sample_points(64)    # float32 np.ndarray (64, 2)
    C = outer.conic()                    # float32 np.ndarray (3, 3): x^T C x = 0
    inside = outer.contains(m.x, m.y)    # True
```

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

Missing or unreadable image files (and `MarkerBank.from_file` I/O failures) raise standard **`FileNotFoundError` / `OSError`**. Invalid `on_error` strings raise **`ValueError`**. All other domain errors inherit from `cctag.CctagError`:

```text
Exception
├── OSError / FileNotFoundError     # Missing or unreadable file path
├── ValueError                      # Invalid on_error policy string
└── cctag.CctagError
    ├── cctag.InvalidParamsError    # Params validation failure (e.g. n_crowns=5, num_threads=0)
    ├── cctag.InvalidImageError     # Corrupt/unsupported image data, bad dtype/ndim, bad color_order
    └── cctag.BankError             # Invalid/empty marker bank or out-of-range marker ID
```

---

## 7. Static Typing (`mypy --strict`)

`cctag-rs` ships a `py.typed` marker and complete PEP 561 stubs in `cctag/_cctag.pyi` (annotated with `ColorOrder`, `ErrorPolicy`, `ImageSource`, and `PILImageLike`). Your downstream project can type-check strictly:

```bash
mypy --strict your_script.py
```

Runnable example scripts are included in [`crates/cctag-py/examples/`](https://github.com/Norman-Francois/cctag-rs/tree/master/crates/cctag-py/examples):

- [`webcam_opencv.py`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-py/examples/webcam_opencv.py) — live OpenCV BGR webcam loop with FPS readout and overlay
- [`batch_photogrammetry.py`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-py/examples/batch_photogrammetry.py) — folder scan with `iter_detect_batch(..., on_error="skip")` and CSV/Parquet export
- [`examples/quickstart.ipynb`](https://github.com/Norman-Francois/cctag-rs/blob/master/examples/quickstart.ipynb) — interactive Jupyter notebook walking through generation, detection, geometry, overlays, and streaming batches
