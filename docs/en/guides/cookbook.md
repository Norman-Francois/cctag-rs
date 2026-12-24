# Cookbook: Recipes & Real-World Examples

Copy-pasteable solutions for the 10 most common `cctag-rs` tasks, inspired by real photogrammetry, robotics, lab imaging, and backend workflows.

---

## 1. Process a 24 MP Folder with Bounded RAM

Keep memory flat even on hundreds of 24+ MP RAW-derived JPEGs or TIFFs.

=== "CLI"

    ```bash
    # Use all CPU cores, but decode/process at most 2 images at once (~2.45 GiB peak RSS)
    cctag detect \
      -i ./photos_24mp \
      --recursive \
      -j 0 \
      --max-concurrent-images 2 \
      --format csv \
      -o results.csv \
      --stats
    ```

    ```text
    images=120 ok=120 errors=0 reliable=842 wall_ms=174120.4 threads=auto
    ```

    On an 8 GB RAM machine, set `--max-concurrent-images 1` (`~760 MiB` peak RSS — all CPU cores still parallelize inside each image; timings are pre-ADR-0040..0042 baseline).

=== "Python"

    ```python
    from pathlib import Path
    import cctag

    params = cctag.Params.three_crowns()
    params.num_threads = None        # None = all CPU cores
    params.max_concurrent_images = 2 # bounded RAM chunk size

    detector = cctag.Detector(params=params)
    paths = sorted(Path("./photos_24mp").rglob("*.jpg"))

    for path, res in zip(paths, detector.iter_detect_batch(paths, reliable_only=True)):
        print(f"{path.name}: {len(res)} reliable marker(s)")
    ```

=== "Rust"

    ```rust
    use cctag_core::{Detector, Params};

    fn main() -> cctag_core::Result<()> {
        let params = Params::three_crowns()
            .with_threads(None)
            .with_max_concurrent_images(2);
        let detector = Detector::new(params)?;

        let img1 = image::open("fixtures/golden/01.png")
            .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
            .to_luma8();
        let img2 = image::open("fixtures/golden/02.png")
            .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
            .to_luma8();

        for (idx, res) in detector.detect_batch(&[&img1, &img2])?.into_iter().enumerate() {
            let markers = res?;
            let reliable = markers.iter().filter(|m| m.is_reliable()).count();
            println!("image #{idx}: {reliable} reliable");
        }
        Ok(())
    }
    ```

---

## 2. Live OpenCV Webcam Detection (`BGR`, Zero Python Copy)

OpenCV captures frames in **`BGR`** channel order. Pass `color_order="bgr"` so `cctag-rs` converts BT.601 luminance natively in Rust without copying channels in Python.

```python
import time
import cv2
import cctag

cap = cv2.VideoCapture(0)
detector = cctag.Detector(params=cctag.Params.three_crowns())

try:
    while True:
        t0 = time.perf_counter()
        ok, frame_bgr = cap.read()
        if not ok:
            break

        # Detect directly from OpenCV BGR ndarray (GIL released)
        markers = detector.detect(frame_bgr, color_order="bgr", reliable_only=True)

        # Draw ellipses, crosshairs, and IDs directly in BGR space
        annotated = markers.draw(frame_bgr, color_order="bgr")

        fps = 1.0 / max(1e-6, time.perf_counter() - t0)
        cv2.putText(annotated, f"{fps:.1f} FPS | {len(markers)} tags", (12, 28),
                    cv2.FONT_HERSHEY_SIMPLEX, 0.8, (0, 255, 0), 2)
        cv2.imshow("cctag-rs webcam", annotated)

        if cv2.waitKey(1) & 0xFF == ord("q"):
            break
finally:
    cap.release()
    cv2.destroyAllWindows()
```

!!! tip "See the full script"
    A complete version with CLI flags (`--camera`, `--crowns`, `--all-candidates`) lives in `crates/cctag-py/examples/webcam_opencv.py`.

---

## 3. Handle 16-bit Scientific TIFF / PNG Images

Many scientific and industrial cameras store 12-bit data inside 16-bit containers (`0..4095` inside `0..65535`). Standard `to_luma8()` right-shifts by 8 and crushes the image to near-black. Use explicit min/max linear normalization instead.

=== "CLI"

    ```bash
    cctag detect -i microscope_16bit.tif --normalize-16bit --overlay preview.png --stats
    ```

    `--normalize-16bit` linearly stretches the min–max dynamic range of `Luma16`, `LumaA16`, `Rgb16`, or `Rgba16` images to `0..255` before running Canny — and applies the same normalization to the saved overlay so you can actually see the image!

=== "Python"

    ```python
    import numpy as np
    import cctag

    # Load a 16-bit array (e.g., via tifffile, imageio, or cv2.IMREAD_UNCHANGED)
    # img16: np.ndarray of dtype uint16
    img16 = np.zeros((512, 512), dtype=np.uint16)  # replace with real image

    lo, hi = int(img16.min()), int(img16.max())
    if hi > lo:
        img8 = ((img16.astype(np.float32) - lo) * (255.0 / (hi - lo))).round().astype(np.uint8)
    else:
        img8 = np.zeros(img16.shape, dtype=np.uint8)

    markers = cctag.detect(img8, crowns=3, reliable_only=True)
    ```

---

## 4. Low-Contrast, Dim, or Motion-Blurred Images

Start with the built-in `low-contrast` preset (which lowers Canny and vote gradient thresholds). If you need finer tuning, dump a starter `params.json` with `init-config` and edit just the fields you need.

=== "CLI"

    ```bash
    # Quick attempt with the built-in preset
    cctag detect -i dim_photo.jpg --preset low-contrast --overlay check.png --stats

    # Fine-tune using an editable JSON config file
    cctag init-config --preset low-contrast -n 3 -o params.json
    # Edit params.json (e.g., lower thr_gradient_mag_in_vote or raise number_of_multires_layers)
    cctag detect -i dim_photo.jpg --config params.json --json
    ```

=== "Python"

    ```python
    import cctag

    params = cctag.Params.for_low_contrast(n_crowns=3)
    params.thr_gradient_mag_in_vote = 900  # optional further tweak

    # Share the exact same configuration with the CLI:
    with open("params.json", "w", encoding="utf-8") as f:
        f.write(params.to_json())

    markers = cctag.detect("dim_photo.jpg", params=params, reliable_only=True)
    ```

=== "Rust"

    ```rust
    use cctag_core::{Detector, Params};

    let mut params = Params::for_low_contrast(3);
    params.thr_gradient_mag_in_vote = 900;
    let detector = Detector::new(params)?;
    let markers = detector.detect_file("dim_photo.jpg")?;
    ```

---

## 5. Detect Very Large Close-Up Markers (`> 250 px` Radius)

The default 4-layer pyramid is tuned for typical photogrammetry marker sizes (`40–250 px` diameter). When a target fills most of the frame, add a 5th (or 6th) pyramid level.

=== "CLI"

    ```bash
    cctag detect -i closeup.jpg --preset large-markers --overlay check.png
    # Or explicitly set 6 layers:
    cctag detect -i closeup.jpg --layers 6 --overlay check.png
    ```

=== "Python"

    ```python
    import cctag

    params = cctag.Params.for_large_markers(n_crowns=3)  # sets 5 pyramid layers
    markers = cctag.detect("closeup.jpg", params=params, reliable_only=True)
    ```

=== "Rust"

    ```rust
    use cctag_core::{Detector, Params};

    let params = Params::for_large_markers(3); // or Params::three_crowns().with_layers(6)
    let detector = Detector::new(params)?;
    let markers = detector.detect_file("closeup.jpg")?;
    ```

---

## 6. Generate Calibrated Multi-Page PDF Sheets

Generate crisp, vector-exact printable targets in **A4**, **US Letter**, or **A3** with crop marks, `#id` labels, optional center crosshairs, and a **50 mm scale verification ruler** on every page.

=== "CLI"

    ```bash
    # All 32 three-crown markers, A4, 35 mm outer radius (default for PDF), with center cross
    cctag generate \
      --n-crowns 3 \
      --ids all \
      --format pdf \
      --paper a4 \
      --add-cross \
      --out ./print_sheets

    # Large A3 calibration sheet for IDs 0, 5, 12
    cctag generate -n 3 --ids 0,5,12 --format pdf --paper a3 --radius-mm 60 --margin-mm 18 --out ./print_sheets
    ```

=== "Python"

    ```python
    import cctag

    pdf_bytes = cctag.generate_pdf_sheet(
        ids=list(range(32)),
        crowns=3,
        paper="a4",           # "a4", "letter", or "a3"
        outer_radius_mm=35.0,
        cell_margin_mm=12.0,
        page_margin_mm=12.0,
        show_id_label=True,
        add_cross=True,
        crop_marks=True,
        show_ruler=True,
    )
    with open("cctag3_sheet_a4.pdf", "wb") as f:
        f.write(pdf_bytes)
    ```

=== "Rust"

    ```rust
    use cctag_core::{render_marker_sheet_pdf, PaperSize, PdfSheetOptions};

    fn main() -> cctag_core::Result<()> {
        let ids: Vec<usize> = (0..16).collect();
        let options = PdfSheetOptions {
            paper: PaperSize::A4,
            outer_radius_mm: 35.0,
            add_cross: true,
            ..PdfSheetOptions::default()
        };
        let pdf_bytes = render_marker_sheet_pdf(&ids, 3, &options)?;
        std::fs::write("cctag3_sheet_a4.pdf", pdf_bytes)?;
        Ok(())
    }
    ```

---

## 7. Project Between Image Pixels & the Marker Plane

Each detected marker includes a 3×3 row-major `homography` mapping **image pixels `(u, v)`** to the **normalized marker plane `(X, Y)`** where the outer ellipse maps to the unit circle `X² + Y² = 1`.

=== "Python"

    ```python
    import cctag

    markers = cctag.detect("fixtures/golden/01.png", reliable_only=True)
    m = markers.by_id(0)
    if m is not None:
        # 3x3 float32 homography matrix (image -> marker plane)
        H = m.homography

        # 4 corners of the circumscribed square [-1, 1]^2 projected back into pixels
        corners_px = m.quad_corners()  # np.ndarray shape (4, 2)

        # Round-trip projection of the marker center
        plane_pt = m.image_to_plane(m.x, m.y)
        img_pt = m.plane_to_image(*plane_pt)
        print(f"plane={plane_pt}, back={img_pt}")
    ```

=== "Rust"

    ```rust
    use cctag_core::{Detector, Params, Point2};

    fn main() -> cctag_core::Result<()> {
        let detector = Detector::new(Params::three_crowns())?;
        let markers = detector.detect_file("fixtures/golden/01.png")?;

        if let Some(m) = markers.iter().find(|m| m.is_reliable()) {
            let p_plane = m.image_to_plane(m.center).unwrap();
            let p_back = m.plane_to_image(p_plane).unwrap();
            let corners = m.quad_corners().unwrap();
            println!("center -> plane {p_plane:?} -> image {p_back:?} | quad[0]={:?}", corners[0]);
        }
        Ok(())
    }
    ```

---

## 8. FastAPI / Cloud In-Memory Detection (`bytes` / `BytesIO`)

`cctag-rs` accepts raw encoded image `bytes`, `bytearray`, and `io.BytesIO` directly — no temporary files and no Pillow dependency required.

```python
from fastapi import FastAPI, UploadFile
import cctag

app = FastAPI()
detector = cctag.Detector(params=cctag.Params.three_crowns())

@app.post("/detect")
async def detect_upload(file: UploadFile):
    raw_bytes = await file.read()
    markers = detector.detect(raw_bytes, reliable_only=True)
    return {
        "count": len(markers),
        "markers": [
            {"id": m.id, "x": m.x, "y": m.y, "quality": m.quality}
            for m in markers
        ],
    }
```

---

## 9. Resilient Batching Over Noisy Datasets (`on_error="skip"` + `tqdm`)

Field folders often contain truncated JPEGs or stray non-image files. Combine `iter_detect_batch` with `on_error="skip"` so one bad file never aborts a 5,000-image job.

```python
from pathlib import Path
from tqdm import tqdm
import cctag

paths = sorted(Path("./noisy_dataset").rglob("*.jpg"))
detector = cctag.Detector(params=cctag.Params.three_crowns())

all_rows = []
for path, result in zip(
    paths,
    tqdm(
        detector.iter_detect_batch(paths, reliable_only=True, on_error="skip"),
        total=len(paths),
        desc="Detecting CCTags",
    ),
):
    for row in result.to_dicts():
        row["image"] = str(path)
        all_rows.append(row)

print(f"Collected {len(all_rows)} reliable marker observations.")
```

*(In the CLI, batch mode automatically records per-file errors cleanly while exiting non-zero if any file failed so CI/pipelines still catch problems. You can also feed curated lists via `--from-file images.txt` or stdin `--from-file -`.)*

---

## 10. Use a Custom Marker Signature Bank

If your lab uses custom concentric radius ratios, load a whitespace-separated bank file (one signature of `2N - 1` ratios per line).

=== "CLI"

    ```bash
    cctag detect -i photo.png --n-crowns 3 --bank ./my_bank.txt --json
    ```

=== "Python"

    ```python
    import cctag

    bank = cctag.MarkerBank.from_file("./my_bank.txt")
    detector = cctag.Detector(params=cctag.Params.three_crowns(), bank=bank)
    markers = detector.detect("photo.png", reliable_only=True)
    ```

=== "Rust"

    ```rust
    use std::fs::File;
    use cctag_core::{Detector, MarkerBank, Params};

    fn main() -> cctag_core::Result<()> {
        let bank = MarkerBank::from_reader(File::open("./my_bank.txt")?)?;
        let detector = Detector::with_bank(Params::three_crowns(), bank)?;
        let markers = detector.detect_file("photo.png")?;
        println!("Found {} candidates", markers.len());
        Ok(())
    }
    ```
