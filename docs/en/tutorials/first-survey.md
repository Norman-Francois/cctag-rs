# Tutorial: Your First Photogrammetry Survey

In this end-to-end tutorial, you will go from **zero to a verified set of sub-pixel marker observations** ready for Agisoft Metashape, AliceVision/Meshroom, or COLMAP — in about 10 minutes.

By the end, you will have:

1. Generated and printed a calibrated **A4 PDF sheet** with 16 CCTag markers and a `50 mm` verification ruler.
2. Photographed your scene following four simple capture rules.
3. Detected all markers across a folder of high-resolution photos with **bounded RAM** and **visual overlays**.
4. Diagnosed any missed target using `--debug-dir`.
5. Inspected the exported table in Python (Pandas / Polars) or your photogrammetry software.

!!! info "Prerequisites"
    You only need the `cctag` CLI installed (see **[Getting Started](getting-started.md)**). Python is only needed for the optional Step 5 inspection snippet.

---

## Step 1 — Generate & Print a Calibrated Marker Sheet

Let's generate 16 three-crown markers (`0..=15`) on **A4 paper** with a subtle center crosshair (`--add-cross`), crop marks, and a `50 mm` scale verification ruler on every page:

```bash
cctag generate \
  --n-crowns 3 \
  --ids 0..=15 \
  --format pdf \
  --paper a4 \
  --add-cross \
  --out ./targets
```

Expected output:

```text
Generated PDF sheet with 16 marker(s) at ./targets/cctag3_sheet_a4.pdf
```

*(Prefer US Letter or A3? Pass `--paper letter` or `--paper a3`. Need larger markers for long-range shots? Add `--radius-mm 50 --margin-mm 14`.)*

!!! warning "Print at **100% / Actual Size**"
    When printing `./targets/cctag3_sheet_a4.pdf`, disable **"Fit to page"** or **"Shrink oversized pages"**.
    After printing, measure the **Verify print scale: 50 mm** ruler at the bottom of the page with a physical ruler. If it does not read `50.0 mm`, re-print at 100% scale.

    Also use **matte paper** (glossy paper creates specular glare that breaks Canny edge detection).

---

## Step 2 — Place Targets & Capture Your Photos

Before pressing the shutter, check these **4 golden rules**:

| Rule | Target guideline | Why it matters |
| :--- | :--- | :--- |
| **Apparent size** | Outer diameter **`40–250 px`** *(absolute min ~`16 px`)* | Too small loses ring contrast; very large (`> 250 px` radius) needs `--layers 5`. |
| **White guard margin** | Clear white ring ≥ **`20–30%`** of outer radius | Needed for the `9×9` Canny kernel and radial identification cuts. |
| **Viewing angle** | Prefer **`≤ 60°`** off-normal *(`a/b ≤ 2.0`)* | Detector works up to `a/b ≤ 8.0` (~82°), but frontal views give the best bundle adjustment precision. |
| **Image border** | Keep targets **fully inside the frame** | Clipped markers can still be found (`0.3–0.4 px` error), but full markers reach `< 0.05 px`. |

Organize your captured photos in a folder, for example:

```text
survey/
├── camera_a/
│   ├── DSC_0001.jpg
│   └── DSC_0002.jpg
└── camera_b/
    └── DSC_0003.jpg
```

---

## Step 3 — Run Batch Detection with Visual Overlays

Now run `cctag detect` recursively across the folder, keeping peak RAM bounded (`--max-concurrent-images 2`), exporting a Metashape-ready CSV table, and saving annotated color overlays so you can visually verify every single detection:

```bash
cctag detect \
  -i ./survey \
  --recursive \
  -j 0 \
  --max-concurrent-images 2 \
  --overlay ./overlays \
  --format metashape \
  -o ./markers_metashape.csv \
  --stats
```

Example terminal output (`stderr` stats + file written to `./markers_metashape.csv`):

```text
images=3 ok=3 errors=0 reliable=14 wall_ms=4280.6 threads=auto
```

Preview of `./markers_metashape.csv`:

```csv
image,marker_id,x_px,y_px,status,quality
./survey/camera_a/DSC_0001.jpg,0,412.318420,298.742157,Reliable,3.104512
./survey/camera_a/DSC_0001.jpg,5,1124.880127,644.102905,Reliable,2.981044
./survey/camera_a/DSC_0002.jpg,0,439.104218,311.558014,Reliable,3.210884
```

*(Need another photogrammetry format? Switch `--format metashape` to `--format meshroom` for AliceVision/Meshroom JSON or `--format colmap` for COLMAP 2D observations.)*

!!! tip "Choosing `--max-concurrent-images` for your RAM"
    - **8 GB RAM, 24 MP photos**: use `--max-concurrent-images 1` (`~760 MiB` peak RSS — all CPU cores are still used inside each photo!).
    - **16 GB RAM, 24 MP photos**: keep the default `--max-concurrent-images 2` (`~2.45 GiB` peak RSS, `~1.45 s/image` pre-ADR-0040..0042 baseline).

---

## Step 4 — Verify & Diagnose Missed Targets

Open a few images in `./overlays/` to confirm green ellipses hug the marker rings cleanly and every `#id` label matches what you printed.

If a marker you expect in `DSC_0003.jpg` is missing, re-run **just that photo** with `--all` and `--debug-dir`:

```bash
cctag detect \
  -i ./survey/camera_b/DSC_0003.jpg \
  --all \
  --debug-dir ./debug_0003
```

Inside `./debug_0003/`, `cctag` writes:

1. A **debug overlay PNG** showing *every* candidate (`Reliable` in green, `Unidentified` / `NoSelectedCuts` / `Rejected` in orange) so you can immediately see whether the marker was *localized* or never *seen* by Canny.
2. A **diagnostic summary JSON** containing luminance min/max/mean/contrast range, per-status counts, and actionable beginner hints (for example, low contrast or 16-bit dynamic range warnings).

See **[Troubleshooting & FAQ](../guides/troubleshooting.md)** for the full visual decision flowchart.

---

## Step 5 — Inspect Results in Python *(Optional)*

You can also run the same workflow in Python or inspect your exported CSV with **Pandas**:

```python
import pandas as pd

df = pd.read_csv("./markers_metashape.csv")

# How many times was each marker seen across the survey?
print(df.groupby("marker_id")["image"].count().sort_values(ascending=False))

# Check average quality per marker
print(df.groupby("marker_id")["quality"].mean().round(2))
```

Or run detection directly in Python with a live progress bar (`tqdm`) and skip corrupt files:

```python
from pathlib import Path
from tqdm import tqdm
import cctag

images = sorted(Path("./survey").rglob("*.jpg"))
detector = cctag.Detector(params=cctag.Params.three_crowns())

rows = []
for path, result in zip(
    images,
    tqdm(detector.iter_detect_batch(images, reliable_only=True, on_error="skip"), total=len(images)),
):
    for m in result:
        rows.append({"image": str(path), "id": m.id, "x": m.x, "y": m.y, "quality": m.quality})

pd.DataFrame(rows).to_csv("survey_python.csv", index=False)
```

---

## Next Steps

- Explore 10 ready-to-copy recipes in the **[Cookbook](../guides/cookbook.md)**.
- Read detailed import steps for Metashape, Meshroom, and COLMAP in **[Photogrammetry Workflows](../guides/photogrammetry-workflows.md)**.
- Keep the **[Troubleshooting & FAQ](../guides/troubleshooting.md)** flowchart handy during field shoots.
