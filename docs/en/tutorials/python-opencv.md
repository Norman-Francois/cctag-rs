# Tutorial: Python & OpenCV Quickstart

This hands-on tutorial walks through detecting CCTag markers in Python with **NumPy** and **OpenCV**, inspecting sub-pixel ellipses and homographies, rendering overlays, and exporting clean tables for analysis.

Prefer an interactive notebook? Open [`examples/quickstart.ipynb`](https://github.com/Norman-Francois/cctag-rs/blob/master/examples/quickstart.ipynb).

---

## Prerequisites

Install `cctag-rs` (import name: `cctag`). Add optional extras if you want DataFrame or Pillow helpers:

```bash
pip install cctag-rs
# Optional:
pip install "cctag-rs[pandas,polars]" opencv-python
```

*(See [Getting Started](getting-started.md#3-installing-the-python-package-cctag-rs) if you are building from source with `maturin`.)*

---

## Step 1 — Generate a Test Image in Memory

No external image is required. `cctag.generate()` returns a `uint8` grayscale NumPy array:

```python
import cctag

img = cctag.generate(marker_id=5, crowns=3, size=512, margin_ratio=0.15)
print(img.shape, img.dtype)  # (512, 512) uint8
```

---

## Step 2 — Reuse a `Detector` & Inspect `DetectionResult`

Whenever you process more than one image or video frame, construct a `Detector` once so parameter validation and marker-bank loading happen only once:

```python
params = cctag.Params.three_crowns()
params.num_threads = None  # None = use all CPU cores (0 raises InvalidParamsError)

detector = cctag.Detector(params=params)
result = detector.detect(img, reliable_only=True)

print(result)         # DetectionResult(total=1, reliable=1)
print(result.ids())   # [5]

marker = result.by_id(5)
assert marker is not None
print(f"center=({marker.x:.2f}, {marker.y:.2f}) quality={marker.quality:.3f} level={marker.pyramid_level}")
```

---

## Step 3 — Use Ellipses & Homographies

Each `Marker` exposes its concentric crown ellipses (innermost to outermost) and a row-major `3 × 3` homography mapping **image pixels → normalized marker plane** (outer ellipse = unit circle):

```python
import numpy as np

outer = marker.outer_ellipse
if outer is not None:
    print(f"a={outer.a:.2f} b={outer.b:.2f} angle={outer.angle:.3f} rad")
    print(f"eccentricity={outer.eccentricity:.3f} bbox={outer.bbox}")

# Project the four corners of the marker's circumscribed square [-1, 1]^2 into pixels
corners = marker.quad_corners()  # float32 (4, 2)

# Vectorized round-trip projection
pts_img = np.array([[marker.x, marker.y]], dtype=np.float32)
pts_plane = marker.image_to_plane_many(pts_img)
pts_back = marker.plane_to_image_many(pts_plane)
print("plane:", pts_plane[0], "back:", pts_back[0])
```

---

## Step 4 — Work Directly with OpenCV (`BGR`)

OpenCV loads frames in **`BGR`** order. Pass `color_order="bgr"` to both `detect()` and `draw()` so conversion runs natively in Rust with zero Python-side channel copy:

```python
import cv2
import cctag

frame_bgr = cv2.imread("fixtures/golden/01.png")
markers = detector.detect(frame_bgr, color_order="bgr", reliable_only=True)

# Overlay ellipses, sub-pixel center cross, and #id labels directly in BGR
annotated_bgr = markers.draw(frame_bgr, color_order="bgr")
cv2.imwrite("overlay_bgr.png", annotated_bgr)
```

!!! warning "Common pitfall: forgetting `color_order=\"bgr\"`"
    Passing an OpenCV frame without `color_order="bgr"` swaps the red and blue luminance weights during BT.601 grayscale conversion. Always specify `color_order="bgr"` for `cv2.imread` and `cv2.VideoCapture` frames.

---

## Step 5 — Export to CSV, JSON, or DataFrames

```python
# Flat JSON array (see Python Guide §4 for CLI vs. Python JSON schema comparison)
json_text = markers.to_json(indent=2)

# CSV string (and optionally write to disk)
csv_text = markers.to_csv("detections.csv")

# Optional DataFrames (install cctag-rs[pandas] or cctag-rs[polars])
# df_pd = markers.to_pandas()
# df_pl = markers.to_polars()
```

---

## Next Steps

- **[Python Guide](../guides/python.md)** — `bytes`/`BytesIO`, `iter_detect_batch` + `tqdm`, GIL & `ThreadPoolExecutor`, Jupyter view, `mypy --strict`.
- **[Python API Reference](../reference/python-api.md)** — full signatures, NumPy-style parameter specs, return types, and exceptions.
- **[Parameters Reference](../reference/parameters.md)** — all 33 `Params` fields and tuning presets.
