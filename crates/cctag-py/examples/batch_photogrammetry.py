#!/usr/bin/env python3
"""Recursive photogrammetry batch detection with bounded RAM and CSV/Parquet export.

Requirements:
    pip install cctag-rs
Optional:
    pip install 'cctag-rs[pandas]' pyarrow   # for Parquet export
    pip install tqdm                         # for a live progress bar

Usage:
    python batch_photogrammetry.py ./images --crowns 3 --csv detections.csv
    python batch_photogrammetry.py ./images --parquet detections.parquet --threads 4
"""

from __future__ import annotations

import argparse
import csv
import importlib
from collections.abc import Iterable
from pathlib import Path
from typing import Any

import cctag

IMAGE_EXTENSIONS = {".png", ".jpg", ".jpeg", ".tif", ".tiff", ".bmp"}

CSV_HEADER = (
    "image",
    "id",
    "status",
    "is_reliable",
    "x",
    "y",
    "a_outer",
    "b_outer",
    "angle_rad",
    "quality",
    "pyramid_level",
    "scale",
)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Recursively detect CCTag markers across a folder of images."
    )
    parser.add_argument("folder", type=Path, help="Root folder to scan recursively.")
    parser.add_argument(
        "--crowns",
        type=int,
        choices=(3, 4),
        default=3,
        help="Number of marker crowns: 3 (IDs 0..31) or 4 (IDs 0..127).",
    )
    parser.add_argument("--threads", type=int, default=None, help="Rayon thread count.")
    parser.add_argument(
        "--max-concurrent",
        type=int,
        default=4,
        help="Chunk size of images kept in RAM simultaneously (default: 4).",
    )
    parser.add_argument(
        "--all-candidates",
        action="store_true",
        help="Include unidentified/rejected candidates in exports.",
    )
    parser.add_argument(
        "--csv",
        type=Path,
        default=Path("detections.csv"),
        help="Output CSV path (default: detections.csv).",
    )
    parser.add_argument(
        "--parquet",
        type=Path,
        default=None,
        help="Optional Parquet output path (requires pandas and pyarrow).",
    )
    return parser.parse_args()


def find_images(root: Path) -> list[Path]:
    return sorted(
        path
        for path in root.rglob("*")
        if path.is_file() and path.suffix.lower() in IMAGE_EXTENSIONS
    )


def maybe_tqdm(
    items: Iterable[cctag.DetectionResult],
    total: int,
) -> Iterable[cctag.DetectionResult]:
    try:
        tqdm_mod = importlib.import_module("tqdm")
    except ImportError:
        return items
    bar = tqdm_mod.tqdm(items, total=total, desc="Detecting CCTags", unit="img")
    return bar  # type: ignore[no-any-return]


def export_parquet(rows: list[dict[str, Any]], output_path: Path) -> None:
    try:
        pd = importlib.import_module("pandas")
    except ImportError:
        print(
            "Skipping Parquet export: pandas is not installed "
            "(pip install 'cctag-rs[pandas]' pyarrow)."
        )
        return
    try:
        df = pd.DataFrame(rows, columns=list(CSV_HEADER))
        df.to_parquet(output_path, index=False)
        print(f"Wrote Parquet table: {output_path}")
    except ImportError:
        print("Skipping Parquet export: pyarrow (or fastparquet) is not installed.")


def main() -> int:
    args = parse_args()
    images = find_images(args.folder)
    if not images:
        print(f"No supported images found under {args.folder}")
        return 0

    print(f"Scanning {len(images)} image(s) from {args.folder} (on_error='skip')...")

    # iter_detect_batch processes at most `max_concurrent` images in RAM per chunk.
    stream = cctag.iter_detect_batch(
        images,
        crowns=args.crowns,
        threads=args.threads,
        max_concurrent=args.max_concurrent,
        reliable_only=not args.all_candidates,
        on_error="skip",
    )

    all_rows: list[dict[str, Any]] = []
    empty_images = 0

    args.csv.parent.mkdir(parents=True, exist_ok=True)
    with args.csv.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=CSV_HEADER, lineterminator="\n")
        writer.writeheader()
        for image_path, result in zip(images, maybe_tqdm(stream, total=len(images))):
            if not result:
                empty_images += 1
                continue
            for marker in result:
                outer = marker.outer_ellipse
                row: dict[str, Any] = {
                    "image": str(image_path),
                    "id": marker.id,
                    "status": str(marker.status),
                    "is_reliable": marker.is_reliable,
                    "x": f"{marker.x:.6f}",
                    "y": f"{marker.y:.6f}",
                    "a_outer": f"{outer.a:.6f}" if outer is not None else "0.000000",
                    "b_outer": f"{outer.b:.6f}" if outer is not None else "0.000000",
                    "angle_rad": f"{outer.angle:.6f}" if outer is not None else "0.000000",
                    "quality": f"{marker.quality:.6f}",
                    "pyramid_level": marker.pyramid_level,
                    "scale": f"{marker.scale:.3f}",
                }
                writer.writerow(row)
                if args.parquet is not None:
                    numeric_row = dict(row)
                    numeric_row["x"] = marker.x
                    numeric_row["y"] = marker.y
                    numeric_row["a_outer"] = outer.a if outer is not None else None
                    numeric_row["b_outer"] = outer.b if outer is not None else None
                    numeric_row["angle_rad"] = outer.angle if outer is not None else None
                    numeric_row["quality"] = marker.quality
                    numeric_row["scale"] = marker.scale
                    all_rows.append(numeric_row)

    print(
        f"Done: wrote CSV {args.csv} "
        f"({len(images) - empty_images}/{len(images)} images with detections)."
    )

    if args.parquet is not None:
        args.parquet.parent.mkdir(parents=True, exist_ok=True)
        export_parquet(all_rows, args.parquet)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
