"""Inline SVG XY charts for parameter-sweep curves."""

from __future__ import annotations

import html
import math
from collections.abc import Callable
from typing import Any

_PALETTE_RS = {3: "#2563eb", 4: "#0d9488"}
_PALETTE_CPP = {3: "#dc2626", 4: "#ea580c"}


def _extract_series(
    rows: list[dict[str, Any]],
    metric_key: str,
    as_percent: bool,
) -> dict[int, list[tuple[float, float]]]:
    by_c: dict[int, list[tuple[float, float]]] = {}
    for row in rows:
        xv = row.get("param_value")
        if not isinstance(xv, (int, float)):
            continue
        if metric_key == "recall":
            yv_raw = row.get("recall")
        else:
            yv_raw = (row.get("error_stats") or {}).get("median")
        if yv_raw is None or not math.isfinite(float(yv_raw)):
            continue
        yv = float(yv_raw) * (100.0 if as_percent else 1.0)
        by_c.setdefault(int(row["n_crowns"]), []).append((float(xv), yv))
    for pts in by_c.values():
        pts.sort(key=lambda t: t[0])
    return by_c


def _grid_elements(
    pad_l: int,
    w: int,
    pad_r: int,
    y_min: float,
    y_max: float,
    as_percent: bool,
    sy: Callable[[float], float],
) -> list[str]:
    ticks = (
        [(v, f"{v:.0f}") for v in (0.0, 25.0, 50.0, 75.0, 100.0)]
        if as_percent
        else [
            (v, f"{v:.2f}")
            for v in (y_min + (y_max - y_min) * f for f in (0.0, 0.25, 0.5, 0.75, 1.0))
        ]
    )
    elems: list[str] = []
    for val, label in ticks:
        yg = sy(val)
        elems.append(
            f'<line x1="{pad_l}" y1="{yg:.1f}" x2="{w - pad_r}" y2="{yg:.1f}" stroke="#e2e8f0" />'
        )
        elems.append(
            f'<text x="{pad_l - 6}" y="{yg + 3:.1f}" text-anchor="end" '
            f'font-size="10" fill="#64748b">{label}</text>'
        )
    return elems


def render_sweep_svg_chart(
    sweep_name: str,
    rust_rows: list[dict[str, Any]],
    cpp_rows: list[dict[str, Any]] | None,
    metric_key: str,
    y_label: str,
    as_percent: bool,
) -> str:
    """Render an inline SVG XY chart comparing Rust vs C++ along a parameter sweep."""
    w, h = 520, 220
    pad_l, pad_r, pad_t, pad_b = 54, 18, 28, 38
    pw, ph = w - pad_l - pad_r, h - pad_t - pad_b

    rs_series = _extract_series(rust_rows, metric_key, as_percent)
    cp_series = _extract_series(cpp_rows or [], metric_key, as_percent)
    all_pts = [pt for pts in list(rs_series.values()) + list(cp_series.values()) for pt in pts]
    if not all_pts:
        return ""

    xs, ys = [p[0] for p in all_pts], [p[1] for p in all_pts]
    x_min, x_max = min(xs), max(xs)
    if x_max <= x_min:
        x_max = x_min + 1.0
    y_min = 0.0
    y_max = 105.0 if as_percent else max(0.5, max(ys) * 1.15)

    def sx(x: float) -> float:
        return pad_l + ((x - x_min) / (x_max - x_min)) * pw

    def sy(y: float) -> float:
        return pad_t + ph - ((y - y_min) / (y_max - y_min)) * ph

    elems: list[str] = [
        f'<svg viewBox="0 0 {w} {h}" class="chart" role="img" '
        f'aria-label="{html.escape(sweep_name)} {html.escape(y_label)}">',
        *_grid_elements(pad_l, w, pad_r, y_min, y_max, as_percent, sy),
        f'<rect x="{pad_l}" y="{pad_t}" width="{pw}" height="{ph}" fill="none" stroke="#cbd5e1" />',
        f'<text x="{pad_l}" y="16" font-size="12" font-weight="600" fill="#0f172a">'
        f"{html.escape(sweep_name)} — {html.escape(y_label)}</text>",
        f'<text x="{pad_l}" y="{h - 10}" font-size="10" fill="#64748b">{x_min:g}</text>',
        f'<text x="{w - pad_r}" y="{h - 10}" text-anchor="end" '
        f'font-size="10" fill="#64748b">{x_max:g}</text>',
    ]

    def plot_series(
        series: dict[int, list[tuple[float, float]]],
        colors: dict[int, str],
        dashed: bool,
        tag: str,
    ) -> None:
        dash_attr = ' stroke-dasharray="5,4"' if dashed else ""
        for crowns, pts in sorted(series.items()):
            col = colors.get(crowns, "#334155")
            coords = " ".join(f"{sx(x):.1f},{sy(y):.1f}" for x, y in pts)
            elems.append(
                f'<polyline fill="none" stroke="{col}" stroke-width="2"'
                f'{dash_attr} points="{coords}" />'
            )
            for x, y in pts:
                elems.append(
                    f'<circle cx="{sx(x):.1f}" cy="{sy(y):.1f}" r="3.2" fill="{col}">'
                    f"<title>{tag} {crowns}c ({x:g}, {y:.2f})</title></circle>"
                )

    plot_series(rs_series, _PALETTE_RS, dashed=False, tag="Rust")
    if cp_series:
        plot_series(cp_series, _PALETTE_CPP, dashed=True, tag="C++")

    elems.append("</svg>")
    return "\n".join(elems)
