# `cctag-rs` — Pure-Rust CCTag Detector for Python

Fast, deterministic, strictly typed ([PEP 561](https://peps.python.org/pep-0561/)) Python bindings for [`cctag-core`](https://github.com/Norman-Francois/cctag-rs/tree/master/crates/cctag-core), an **unofficial, independent pure-Rust** port of [`alicevision/CCTag`](https://github.com/alicevision/CCTag) (not affiliated with, maintained by, or endorsed by the AliceVision organization) with no C++ or OpenCV runtime dependencies required.

> **Package vs. import name**: install with `pip install cctag-rs`, import with `import cctag`.

## Installation

```bash
pip install cctag-rs
# Optional dataframe / image extras:
pip install "cctag-rs[pandas,polars,pillow]"
```

### Building from source (local development)

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install maturin numpy
maturin develop -m crates/cctag-py/Cargo.toml --release
```

## Quick Start

### 1. From a file path, encoded bytes, NumPy array, or OpenCV (`BGR`)

```python
import cctag

# From a file path (PNG, JPEG, TIFF, BMP) or encoded bytes / io.BytesIO
markers = cctag.detect("photo.jpg")
for m in markers.reliable:
    print(f"ID={m.id} center=({m.x:.2f}, {m.y:.2f}) quality={m.quality:.3f}")

# Directly from OpenCV (native BGR, zero Python-side channel copy)
import cv2
frame_bgr = cv2.imread("photo.jpg")
markers = cctag.detect(frame_bgr, color_order="bgr", crowns=3, threads=4)
```

### 2. `Params` presets, JSON configs, reusable `Detector`, and streaming batch

```python
params = cctag.Params.for_low_contrast(n_crowns=3)
params.num_threads = 4
# Save or reload JSON compatible with the CLI:
cfg_json = params.to_json()
params = cctag.Params.from_json(cfg_json)

detector = cctag.Detector(params=params)
# Bounded-RAM lazy streaming with per-item error skipping:
for res in detector.iter_detect_batch(
    ["img_01.png", "img_02.png", "img_03.png"],
    reliable_only=True,
    on_error="skip",
):
    centers = res.centers()  # np.ndarray float32 (N, 2)
    csv_text = res.to_csv()  # also: res.to_pandas(), res.to_polars(), res.to_json()
```

### 3. Geometry, homography, and RGB/BGR overlay

```python
m = markers.by_id(0)
if m is not None:
    H = m.homography                 # np.ndarray float32 (3, 3)
    corners = m.quad_corners()       # np.ndarray float32 (4, 2)
    pt_plane = m.image_to_plane(m.x, m.y)

# Visual overlay (returns BGR if color_order="bgr", RGB otherwise)
annotated_bgr = markers.draw(frame_bgr, color_order="bgr")
```

### 4. Printable target generation (PNG / SVG / PDF)

```python
# add_cross=True adds a centered gray cross (matching alicevision/CCTag --addCross)
img_marker = cctag.generate(marker_id=5, crowns=3, size=600, add_cross=True)
svg_text = cctag.generate_svg(marker_id=5, crowns=3, outer_radius_mm=50.0, add_cross=True)
pdf_bytes = cctag.generate_pdf_sheet(ids=list(range(16)), crowns=3, paper="a4")
```

### 5. Exceptions and Full Documentation

- Missing or unreadable files raise `FileNotFoundError` / `OSError`; invalid `on_error` raises `ValueError`.
- Domain exception hierarchy: `CctagError` ← `InvalidParamsError`, `InvalidImageError`, `BankError`.
- Interactive notebook: [`examples/quickstart.ipynb`](https://github.com/Norman-Francois/cctag-rs/blob/master/examples/quickstart.ipynb).
- Full Python Guide (geometry, GIL, streaming batch, Jupyter, `mypy --strict`): [norman-francois.github.io/cctag-rs/guides/python/](https://norman-francois.github.io/cctag-rs/guides/python/).
- Complete Python API Reference (NumPy-style docstrings, parameters, return types, exceptions): [norman-francois.github.io/cctag-rs/reference/python-api/](https://norman-francois.github.io/cctag-rs/reference/python-api/).
- Python & OpenCV Quickstart Tutorial: [norman-francois.github.io/cctag-rs/tutorials/python-opencv/](https://norman-francois.github.io/cctag-rs/tutorials/python-opencv/).
