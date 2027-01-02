#!/usr/bin/env python3
"""Generate challenging synthetic CCTag benchmark datasets with exact ground truth.

Outputs PNG images (`images/*.png`) and a `ground_truth.json` manifest so that
both `cctag` (Rust) and `alicevision/CCTag` (`./detection`) can be evaluated on
the exact same frames across parameter sweeps, stress scenarios, false-positive
textures, and high-resolution multi-marker scaling scenes.
"""

from __future__ import annotations

__all__ = [
    "ImageSpec",
    "MarkerPlacement",
    "build_suite_specs",
    "generate_dataset",
    "render_image_spec",
]

import argparse
import json
import sys
from pathlib import Path
from typing import Any

import numpy as np
from PIL import Image

if __package__ in (None, ""):  # pragma: no cover - direct script execution
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from bench.bank import load_bank_signatures
    from bench.schema import ImageSpec, MarkerPlacement
    from bench.synth import build_suite_specs, render_image_spec
else:
    from .bank import load_bank_signatures
    from .schema import ImageSpec, MarkerPlacement
    from .synth import build_suite_specs, render_image_spec


def _manifest_entry(
    spec: ImageSpec, rel_path: str, gt_markers: list[dict[str, Any]]
) -> dict[str, Any]:
    return {
        "id": spec.case_id,
        "path": rel_path,
        "width": spec.width,
        "height": spec.height,
        "n_crowns": spec.n_crowns,
        "bit_depth": spec.bit_depth,
        "normalize_16bit": spec.bit_depth == 16,
        "recommended_layers": spec.recommended_layers,
        "category": spec.category,
        "sweep": spec.sweep,
        "param_name": spec.param_name,
        "param_value": spec.param_value,
        "markers": gt_markers,
        "degradation": {
            "sigma_blur": spec.sigma_blur,
            "motion_blur_len": spec.motion_blur_len,
            "motion_blur_angle_deg": spec.motion_blur_angle_deg,
            "sigma_noise": spec.sigma_noise,
            "poisson_noise": spec.poisson_noise,
            "vignette_strength": spec.vignette_strength,
            "gradient_strength": spec.gradient_strength,
            "glare_strength": spec.glare_strength,
            "background_kind": spec.background_kind,
        },
    }


def generate_dataset(
    out_dir: Path,
    suite: str = "standard",
    crowns: str = "both",
    ids_mode: str = "critical",
    seed: int = 271828,
) -> Path:
    """Render all images in `suite` and write `ground_truth.json` inside `out_dir`."""
    out_dir.mkdir(parents=True, exist_ok=True)
    images_dir = out_dir / "images"
    images_dir.mkdir(parents=True, exist_ok=True)

    crowns_list = [3, 4] if crowns == "both" else [int(crowns)]
    sigs_by_crowns = {c: load_bank_signatures(c) for c in crowns_list}
    if not sigs_by_crowns:
        raise ValueError("empty crowns selection")

    specs = build_suite_specs(suite, crowns_list, ids_mode, seed)
    manifest_images: list[dict[str, Any]] = []

    for spec in specs:
        arr, gt_markers = render_image_spec(spec, sigs_by_crowns[spec.n_crowns], seed)
        filename = f"{spec.case_id}.png"
        if arr.dtype == np.uint16:
            Image.fromarray(arr, mode="I;16").save(images_dir / filename)
        else:
            Image.fromarray(arr, mode="L").save(images_dir / filename)
        manifest_images.append(_manifest_entry(spec, f"images/{filename}", gt_markers))

    manifest = {
        "schema_version": 1,
        "suite": suite,
        "crowns": crowns_list,
        "seed": seed,
        "image_count": len(manifest_images),
        "images": manifest_images,
        "specs_meta": {
            "total_gt_markers": sum(len(item["markers"]) for item in manifest_images),
            "note": "Coordinates follow OpenCV pixel-center convention: (0,0) = top-left center.",
        },
    }
    gt_path = out_dir / "ground_truth.json"
    gt_path.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    return gt_path


def _parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--out",
        type=Path,
        required=True,
        help="Destination directory for images/ and ground_truth.json.",
    )
    parser.add_argument(
        "--suite",
        choices=[
            "quick",
            "standard",
            "sweeps",
            "stress",
            "false-positives",
            "scaling",
            "all",
            "bank-coverage",
        ],
        default="standard",
        help="Synthetic scenario suite to generate (default: standard).",
    )
    parser.add_argument(
        "--crowns",
        choices=["3", "4", "both"],
        default="both",
        help="Target crown families to generate (default: both).",
    )
    parser.add_argument(
        "--ids",
        default="critical",
        help="ID subset preset: 'sample', 'critical', 'all', or comma-separated indices.",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=271828,
        help="Deterministic NumPy PRNG seed (default: 271828).",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = _parse_args(argv)
    gt_path = generate_dataset(
        out_dir=args.out,
        suite=args.suite,
        crowns=args.crowns,
        ids_mode=args.ids,
        seed=args.seed,
    )
    manifest = json.loads(gt_path.read_text(encoding="utf-8"))
    print(
        f"Generated {manifest['image_count']} image(s) "
        f"({manifest['specs_meta']['total_gt_markers']} ground-truth markers) -> {gt_path}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
