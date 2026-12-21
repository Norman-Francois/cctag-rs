# Python Developer Guide (`cctag` / `cctag-rs`)

This guide documents the installation, architecture, and full usage of the **`cctag-rs`** Python package (`import cctag`), built on top of [`cctag-core`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core) via **PyO3**, **`rust-numpy`**, and **Maturin** ([ADR-0038](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0038-binding-python-pyo3.md)).

- **Zero C++ / OpenCV dependencies**: only `numpy >= 1.22` is required at runtime.
- **Zero-copy on C-contiguous arrays**: direct reads from 2D (`H×W`) and 3D (`H×W×1|3|4`) NumPy buffers.
- **Native OpenCV `BGR` / `BGRA` support**: direct conversion to BT.601 luminance in Rust without allocating an intermediate color copy (`color_order="bgr"`).
- **GIL released**: all heavy computations (`detect`, `detect_batch`, `draw_overlay`, `generate`) release the GIL (`py.allow_threads`), enabling both Python multi-threading and native Rayon parallelism.
- **Strict PEP 561 typing**: full type stubs (`_cctag.pyi` + `py.typed`) validated under `mypy --strict`.

---

## 1. Installation and Prerequisites

### Local development environment (from the repository)

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install maturin numpy

# Build and install in editable mode (optimized release)
maturin develop -m crates/cctag-py/Cargo.toml --release
```

### Optional dependencies (extras)

| Extra | Usage |
| :--- | :--- |
| `pandas` (`>= 1.5`) | Enables `DetectionResult.to_pandas()` |
| `polars` (`>= 0.20`) | Enables `DetectionResult.to_polars()` |
| `pillow` (`>= 9.0`) | Direct reading of `PIL.Image.Image` objects (duck-typing still works without the extra) |
| `dev` | `pytest`, `mypy`, `ruff` for running tests and strict checks |

```bash
pip install 'cctag-rs[pandas,pillow]'
```

---

## 2. Quick Start (Polymorphic Inputs)

The `cctag.detect()` function accepts any of the following:
- a file path (`str` or `pathlib.Path`: PNG, JPEG, BMP, TIFF);
- a `uint8` `np.ndarray`:
  - `(H, W)` or `(H, W, 1)` (grayscale),
  - `(H, W, 3)` (`RGB` or `BGR`),
  - `(H, W, 4)` (`RGBA` or `BGRA`, alpha channel ignored);
- a `PIL.Image.Image` (or any object exposing `.mode`, `.size`, `.convert()`, and `__array__()`).

```python
import cctag

# 1. From a file
markers = cctag.detect("fixtures/golden/01.png", reliable_only=True)
for m in markers:
    print(f"ID={m.id} center=({m.x:.2f}, {m.y:.2f}) quality={m.quality:.3f}")

# 2. From OpenCV (native BGR, zero color copy)
import cv2
frame_bgr = cv2.imread("photo.jpg")
markers = cctag.detect(frame_bgr, color_order="bgr", crowns=3, threads=4)

# 3. From a non-contiguous NumPy view or ROI (handled automatically)
roi = frame_bgr[100:900, 200:1200]
markers_roi = cctag.detect(roi, color_order="bgr")
```

> [!IMPORTANT]
> By default, `color_order="rgb"`. If the image comes from `cv2.imread()` or an OpenCV video stream, pass **`color_order="bgr"`** to preserve the channel order during BT.601 luminance conversion and overlay rendering.

---

## 3. Public API Reference

### Core functions

| Function | Summary signature | Role |
| :--- | :--- | :--- |
| `detect` | `(source, *, params=None, crowns=3, threads=None, reliable_only=False, color_order="rgb") -> DetectionResult` | Single-image detection. |
| `detect_batch` | `(sources, *, params=None, crowns=3, threads=None, max_concurrent=None, reliable_only=False, color_order="rgb") -> list[DetectionResult]` | Parallel batch detection (order preserved, GIL released). |
| `draw_overlay` | `(image, markers, *, style=None, color_order="rgb") -> NDArray[uint8]` | Draws ellipses, subpixel crosses, and IDs as `(H, W, 3)` RGB or BGR. |
| `generate` | `(marker_id, *, crowns=3, size=600, margin_ratio=0.15, add_cross=False) -> NDArray[uint8]` | Generates an `8×8` supersampled `size × size` target. |
| `generate_svg` | `(marker_id, *, crowns=3, outer_radius_mm=50.0, margin_mm=15.0, show_id_label=True, add_cross=False) -> str` | Generates a vector SVG target sized in millimeters. |

### Exported classes

- `Detector(params=None, bank=None)` — reusable detector (avoids reloading the bank on every frame in a video stream or directory).
- `Params(...)` — all 33 pipeline parameters plus 6 domain presets.
- `MarkerBank(n_crowns=3)` — signature bank (`from_file`, `from_text`, `identify`, `identify_zero_based`).
- `DetectionResult` — `Sequence[Marker]`-compatible container with NumPy/CSV/JSON/DataFrame/HTML exports.
- `Marker` — detected marker (frozen/immutable).
- `Ellipse` — fitted ellipse (`a >= b > 0`, `angle ∈ (-π/2, π/2]`).
- `Status` — `IntEnum` (`Reliable`, `Unidentified`, `NoSelectedCuts`, `Rejected`).
- `OverlayStyle` — colors and drawing options for `draw_overlay`.

---

## 4. Configuration (`Params` and `MarkerBank`)

### Ready-to-use presets

```python
p3 = cctag.Params.three_crowns()          # 3 crowns (IDs 0..31)
p4 = cctag.Params.four_crowns()           # 4 crowns (IDs 0..127)
large = cctag.Params.for_large_markers(3) # 5 pyramid levels for very large targets
low_c = cctag.Params.for_low_contrast(3)  # Lowered Canny thresholds (0.005 / 0.02) and vote=1200
low_m = cctag.Params.low_memory(3)        # max_concurrent_images=1 (low RAM on 24+ MP)
loc   = cctag.Params.localize_only(3)     # Geometry only, without Orazio identification
```

### Fine-tuning the 33 parameters

All fields of `cctag_core::Params` (detailed in [parameter-reference.md](parameter-reference.md)) are readable/writable and accepted as keyword arguments at construction time:

```python
params = cctag.Params(
    n_crowns=3,
    canny_thr_low=0.01,
    canny_thr_high=0.04,
    number_of_multires_layers=5,
    number_of_processed_multires_layers=5,
    num_threads=4,
    max_concurrent_images=2,
)
params.seed = 271828
params.validate()          # Raises InvalidParamsError if inconsistent
cfg_dict = params.to_dict() # Dictionary of all 33 parameters
params_copy = params.copy()
```

### Custom bank (`MarkerBank`)

```python
bank = cctag.MarkerBank.from_file("my_bank.txt")
# or from a string:
# bank = cctag.MarkerBank.from_text("2.0 1.666667 1.428571 1.25 1.111111\n")

detector = cctag.Detector(params=cctag.Params.three_crowns(), bank=bank)
res = detector.detect("target.png", reliable_only=True)
```

> Note on indexing conventions: `Marker.id` and `MarkerBank.identify_zero_based(ratios)` return **0-based** indices (`0..31` / `0..127`), whereas `MarkerBank.identify(ratios)` preserves the **1-based** indexing of C++ `CCTagMarkersBank::identify()`.

---

## 5. Working with `DetectionResult`, `Marker`, and `Ellipse`

### Filtering and fast exports (`DetectionResult`)

`DetectionResult` implements `collections.abc.Sequence[Marker]` (`len`, iteration, indexing, slicing):

```python
res = cctag.detect("photo.jpg")

reliable = res.reliable              # DetectionResult subset (Status.Reliable only)
m0 = res.by_id(0)                    # First reliable marker with ID 0 (or None)
by_id_map = res.to_dict_by_id()      # dict[int, Marker]

centers = res.centers()              # float32 np.ndarray of shape (N, 2)
ids = res.ids()                      # list[int | None]

csv_str = res.to_csv("out.csv")      # Writes to disk if a path is provided
json_str = res.to_json(indent=2)     # JSON identical to the CLI
df_pd = res.to_pandas()              # Requires pandas
df_pl = res.to_polars()              # Requires polars
```

In a **Jupyter** notebook, displaying `res` directly calls `_repr_html_()` and renders a summary HTML table (ID, center, quality, level, status).

### Subpixel geometry and homography (`Marker` & `Ellipse`)

```python
m = res.reliable[0]

# Identity, center, and quality
print(m.id, m.center, m.x, m.y, m.quality, m.pyramid_level, m.scale, m.status)

# Homography image -> normalized plane (outer ellipse = unit circle centered at (0, 0))
H = m.homography                     # float32 np.ndarray (3, 3)
corners = m.quad_corners()           # float32 np.ndarray (4, 2): corners of [-1, 1]^2 in the image
bbox = m.bbox                        # (xmin, ymin, xmax, ymax) or None

# Single-point or vectorized (N, 2) projections
pt_plane = m.image_to_plane(m.x, m.y)
pt_img = m.plane_to_image(0.0, 0.0)

import numpy as np
pts = np.array([[m.x, m.y], [corners[0, 0], corners[0, 1]]], dtype=np.float32)
pts_plane = m.image_to_plane_many(pts)   # float32 np.ndarray (N, 2)
pts_back = m.plane_to_image_many(pts_plane)

# Concentric ellipses (from innermost to outermost)
outer = m.outer_ellipse
if outer is not None:
    print(outer.center, outer.a, outer.b, outer.angle, outer.area, outer.eccentricity)
    contour = outer.sample_points(64)    # float32 np.ndarray (64, 2)
    C = outer.conic()                    # float32 np.ndarray (3, 3): x^T C x = 0
    inside = outer.contains(m.x, m.y)    # True
```

---

## 6. Parallel Batching, Python Multi-Threading, and RAM

### `detect_batch` (bounded Rayon parallelism)

```python
from pathlib import Path

files = sorted(Path("/data/site").glob("*.JPG"))
params = cctag.Params.three_crowns()
params.num_threads = 0               # None or 0 -> auto (0 raises in Python? Use None for auto!)
```

> [!NOTE]
> In Python, **`params.num_threads = None`** means "use all cores automatically", `1` means sequential, and `>= 2` fixes the thread count. (Passing `0` raises `InvalidParamsError`, unlike the CLI flag `-j 0`).

```python
params = cctag.Params(n_crowns=3, num_threads=None, max_concurrent_images=2)
results = cctag.detect_batch(files, params=params, reliable_only=True)
```

- The order of `results` matches the order of `files` exactly.
- `max_concurrent_images=2` bounds peak memory to **~2.45 GiB** on 24 MP (`6016×4000`) photos, even with 12+ CPU threads.

### Concurrent calls from Python threads

Since all compute calls release the GIL (`py.allow_threads`), you can call `detector.detect(...)` from a `concurrent.futures.ThreadPoolExecutor`:

```python
from concurrent.futures import ThreadPoolExecutor

detector = cctag.Detector(cctag.Params(n_crowns=3, num_threads=1))
with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(lambda p: detector.detect(p, reliable_only=True), files))
```

---

## 7. Color Overlay (RGB / BGR) and Target Generator

### Visual overlay

```python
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

# On an OpenCV BGR image: returns a directly displayable BGR array
annotated_bgr = res.draw(frame_bgr, style=style, color_order="bgr")
cv2.imwrite("check.png", annotated_bgr)

# Or directly from a file path (in RGB for matplotlib/Pillow)
annotated_rgb = cctag.draw_overlay("photo.jpg", res, style=style, color_order="rgb")
```

### Printable target generator (PNG / SVG)

The `add_cross=True` option adds a **small gray centered cross** inside the white inner disk (`--addCross` from `alicevision/CCTag`), useful for optical alignment or theodolite measurements without affecting detection.

```python
# 8x8 supersampled NumPy uint8 target (H, W)
img = cctag.generate(marker_id=5, crowns=3, size=512, margin_ratio=0.15, add_cross=True)

# Vector SVG target in millimeters (ready to print)
svg = cctag.generate_svg(
    marker_id=5,
    crowns=3,
    outer_radius_mm=50.0,
    margin_mm=15.0,
    show_id_label=True,
    add_cross=True,
)
with open("cctag3_0005.svg", "w", encoding="utf-8") as f:
    f.write(svg)
```

---

## 8. Error Handling and Static Typing

### Exception hierarchy

```text
Exception
 └── cctag.CctagError
      ├── cctag.InvalidParamsError   (e.g. n_crowns=5, num_threads=0, invalid Canny thresholds)
      ├── cctag.InvalidImageError    (e.g. dtype != uint8, invalid shape, unknown color_order, missing file)
      └── cctag.BankError            (e.g. empty bank, invalid format, unknown signature)
```

System I/O errors when opening a bank (`MarkerBank.from_file`) raise `OSError` / `FileNotFoundError`.

### Static type checking (`mypy --strict`)

The package ships with `py.typed` and `_cctag.pyi`:

```bash
mypy --strict my_script.py
```
