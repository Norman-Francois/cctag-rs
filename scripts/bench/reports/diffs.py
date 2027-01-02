"""Annotated PNG visual diff overlay rendering."""

from __future__ import annotations

from collections.abc import Mapping
from pathlib import Path
from typing import Any

from ..metrics import is_ab_divergence, is_gt_failure
from ..schema import EngineRun, InputItem


def _draw_ring(
    draw: Any,
    scale: float,
    x: float,
    y: float,
    r: float,
    color: tuple[int, int, int],
    label: str,
) -> None:
    px, py = x * scale, y * scale
    draw.ellipse((px - r, py - r, px + r, py + r), outline=color, width=2)
    draw.text((px + r + 3, py - 6), label, fill=color)


def _unique_diff_filename(case_id: str, used_names: set[str]) -> str:
    stem = case_id.replace("/", "_").replace(" ", "_").replace("#", "_")
    candidate = f"{stem}_diff.png"
    suffix = 2
    while candidate in used_names:
        candidate = f"{stem}_{suffix}_diff.png"
        suffix += 1
    used_names.add(candidate)
    return candidate


def _annotate_ab_overlay(draw: Any, scale: float, ab_img: dict[str, Any]) -> None:
    for pair in ab_img.get("pairs", []):
        col = (22, 163, 74) if pair["same_id"] else (245, 158, 11)
        _draw_ring(
            draw,
            scale,
            float(pair["x"]),
            float(pair["y"]),
            10.0,
            col,
            f"#{pair['id']} ({pair['dist']:.2f}px)",
        )
    for pt in ab_img.get("rust_only_pts", []):
        _draw_ring(
            draw, scale, float(pt["x"]), float(pt["y"]), 12.0, (37, 99, 235), f"RS #{pt['id']}"
        )
    for pt in ab_img.get("cpp_only_pts", []):
        _draw_ring(
            draw, scale, float(pt["x"]), float(pt["y"]), 14.0, (220, 38, 38), f"C++ #{pt['id']}"
        )


def _annotate_gt_overlay(
    draw: Any,
    scale: float,
    recs: list[Any],
    gt_img: dict[str, Any],
) -> None:
    for r in recs:
        if r.is_reliable:
            _draw_ring(draw, scale, r.x, r.y, 10.0, (22, 163, 74), f"RS #{r.id}")
    for missed in gt_img.get("unmatched_gt", []):
        _draw_ring(
            draw,
            scale,
            float(missed["x"]),
            float(missed["y"]),
            13.0,
            (220, 38, 38),
            f"MISS #{missed['id']}",
        )
    for extra in gt_img.get("extra_preds", []):
        _draw_ring(
            draw,
            scale,
            float(extra["x"]),
            float(extra["y"]),
            11.0,
            (245, 158, 11),
            f"FP #{extra['id']}",
        )


def render_diff_overlays(
    items: list[InputItem],
    rust: EngineRun,
    cpp: EngineRun | None,
    rust_gt: Mapping[str, Any] | None,
    ab_parity: Mapping[str, Any] | None,
    diffs_dir: Path,
) -> dict[str, str]:
    """Render annotated PNG diff overlays for diverging or failing images."""
    from PIL import Image, ImageDraw

    diffs_dir.mkdir(parents=True, exist_ok=True)
    saved: dict[str, str] = {}
    used_names: set[str] = set()

    for item in items:
        p_str = str(item.path)
        ab_img = (ab_parity or {}).get("per_image", {}).get(p_str)
        gt_img = (rust_gt or {}).get("per_image", {}).get(p_str)
        if not (is_ab_divergence(ab_img) or is_gt_failure(gt_img)):
            continue

        with Image.open(item.path) as raw_im:
            base = raw_im.convert("RGB")
        scale = 1.0
        if base.width > 1600:
            scale = 1600.0 / base.width
            base = base.resize(
                (1600, max(1, int(round(base.height * scale)))),
                Image.Resampling.BILINEAR,
            )
        draw = ImageDraw.Draw(base)

        if ab_img is not None:
            _annotate_ab_overlay(draw, scale, ab_img)
        elif gt_img is not None:
            _annotate_gt_overlay(draw, scale, rust.detections.get(p_str, []), gt_img)

        if cpp is not None and p_str in cpp.errors:
            draw.text((8, 8), f"C++ ERROR: {cpp.errors[p_str]}", fill=(220, 38, 38))

        safe_name = _unique_diff_filename(item.case_id, used_names)
        base.save(diffs_dir / safe_name)
        saved[p_str] = safe_name

    return saved
