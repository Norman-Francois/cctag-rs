"""CSV and Markdown report writers for `scripts/bench`."""

from __future__ import annotations

import csv
from pathlib import Path
from typing import Any

from ..schema import InputItem


def fmt_num(val: float | int | None, digits: int = 2, suffix: str = "") -> str:
    """Format an optional numeric value or return `-` when absent."""
    if val is None:
        return "-"
    if isinstance(val, int):
        return f"{val}{suffix}"
    return f"{val:.{digits}f}{suffix}"


def fmt_pct(val: float | None) -> str:
    """Format an optional `[0, 1]` ratio as a percentage string."""
    if val is None:
        return "-"
    return f"{val * 100.0:.2f}%"


def write_csv_report(
    path: Path,
    items: list[InputItem],
    rust_perf: dict[str, Any],
    cpp_perf: dict[str, Any] | None,
    rust_gt: dict[str, Any] | None,
    cpp_gt: dict[str, Any] | None,
    ab_parity: dict[str, Any] | None,
) -> None:
    """Write per-image timings, counts, parity deltas, and GT errors to CSV."""
    header = [
        "case_id",
        "path",
        "width",
        "height",
        "n_crowns",
        "category",
        "rust_median_ms",
        "rust_reliable",
        "cpp_median_ms",
        "cpp_reliable",
        "matched",
        "ab_median_delta_px",
        "ab_max_delta_px",
        "gt_count",
        "rust_recall",
        "rust_precision",
        "rust_gt_median_err_px",
        "cpp_recall",
        "cpp_gt_median_err_px",
    ]
    with path.open("w", newline="", encoding="utf-8") as f:
        wtr = csv.writer(f)
        wtr.writerow(header)
        for item in items:
            p_str = str(item.path)
            r_ms = (rust_perf.get("per_image", {}).get(p_str) or {}).get("median")
            c_ms = ((cpp_perf or {}).get("per_image", {}).get(p_str) or {}).get("median")
            ab_row = (ab_parity or {}).get("per_image", {}).get(p_str) or {}
            r_gt_row = (rust_gt or {}).get("per_image", {}).get(p_str) or {}
            c_gt_row = (cpp_gt or {}).get("per_image", {}).get(p_str) or {}
            r_rel = ab_row.get("rust_reliable", r_gt_row.get("reliable_count"))
            c_rel = ab_row.get("cpp_reliable", c_gt_row.get("reliable_count"))
            wtr.writerow(
                [
                    item.case_id,
                    p_str,
                    item.width or "",
                    item.height or "",
                    item.n_crowns,
                    item.category,
                    r_ms if r_ms is not None else "",
                    r_rel if r_rel is not None else "",
                    c_ms if c_ms is not None else "",
                    c_rel if c_rel is not None else "",
                    ab_row.get("matched", ""),
                    ((ab_row.get("delta_stats") or {}).get("median")) or "",
                    ((ab_row.get("delta_stats") or {}).get("max")) or "",
                    r_gt_row.get("gt_count", ""),
                    r_gt_row.get("recall", ""),
                    r_gt_row.get("precision", ""),
                    ((r_gt_row.get("error_stats") or {}).get("median")) or "",
                    c_gt_row.get("recall", ""),
                    ((c_gt_row.get("error_stats") or {}).get("median")) or "",
                ]
            )


def _perf_row(p: dict[str, Any]) -> str:
    wt = (p.get("wall_total_ms") or {}).get("median")
    return (
        f"| {p['name']} | {p['mode']} | {p['image_count']} | {fmt_num(wt)} | "
        f"{fmt_num(p.get('mpix_per_sec'), 2)} | {fmt_num(p.get('peak_rss_mb'), 1)} "
        f"| {p['total_reliable']} |"
    )


def _ab_lines(ab: dict[str, Any]) -> list[str]:
    lines = [
        "",
        "## A/B Parity (`cctag-rs` vs `alicevision/CCTag`)",
        "",
        f"- C++ Reliable: **{ab['cpp_reliable']}**, Rust Reliable: "
        f"**{ab['rust_reliable']}**, Matched (same ID <= {ab['tolerance_px']} px): "
        f"**{ab['matched']}**",
        f"- Recall vs C++: **{fmt_pct(ab['recall_vs_cpp'])}**, Precision vs C++: "
        f"**{fmt_pct(ab['precision_vs_cpp'])}**, ID mismatches: "
        f"**{ab['id_mismatches']}**",
        "",
        "| Scope | Count | Median Δ (px) | p95 Δ (px) | Max Δ (px) | Mean dx (px) | Mean dy (px) |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    for label, key in (
        ("All matched", "delta_all"),
        ("Level 0 (ADR-0035)", "delta_level_0"),
        ("Level > 0 (S6)", "delta_level_gt0"),
    ):
        blk = ab[key]
        d = blk["dist"]
        lines.append(
            f"| {label} | {d['count']} | {fmt_num(d['median'], 4)} "
            f"| {fmt_num(d['p95'], 4)} | {fmt_num(d['max'], 4)} "
            f"| {fmt_num(blk['dx']['mean'], 4)} | {fmt_num(blk['dy']['mean'], 4)} |"
        )
    return lines


def _gt_lines(r_gt: dict[str, Any], c_gt: dict[str, Any] | None) -> list[str]:
    lines = [
        "",
        "## Ground-Truth Accuracy",
        "",
        "| Engine | GT | TP | FP | FN | Recall | Precision | Median Err (px) | p95 Err (px) |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for name, gt in (("cctag-rs", r_gt), ("alicevision/CCTag", c_gt)):
        if not gt:
            continue
        ea = gt["error_all"]
        lines.append(
            f"| {name} | {gt['gt_markers']} | {gt['tp']} | {gt['fp']} | {gt['fn']} | "
            f"{fmt_pct(gt['recall'])} | {fmt_pct(gt['precision'])} | "
            f"{fmt_num(ea['median'], 4)} | {fmt_num(ea['p95'], 4)} |"
        )
    return lines


def build_markdown_summary(payload: dict[str, Any]) -> str:
    """Render a clean Markdown benchmark summary."""
    env = payload["environment"]
    rp = payload["rust_perf"]
    cp = payload.get("cpp_perf")
    r_in = payload.get("rust_in_process_perf")
    ab = payload.get("ab_parity")
    r_gt = payload.get("rust_gt")
    c_gt = payload.get("cpp_gt")
    base = payload.get("baseline_diff")

    lines = [
        "# cctag-rs Benchmark Report",
        "",
        f"- **Host**: `{env.get('cpu_model')}` ({env.get('cpu_count')} CPUs, "
        f"`{env.get('platform')}`)",
        f"- **Rust**: `{env.get('rust_version') or 'cctag'}` "
        f"(`git {env.get('git_sha') or 'n/a'}`, threads=`{env.get('threads')}`)",
    ]
    if cp:
        lines.append(f"- **C++ Oracle**: `{env.get('cpp_bin')}`")

    lines.extend(
        [
            "",
            "## Performance & Memory",
            "",
            "| Engine | Mode | Images | Median Wall (ms) | Throughput (MP/s) "
            "| Peak RSS (MB) | Reliable Markers |",
            "|---|---|---:|---:|---:|---:|---:|",
            _perf_row(rp),
        ]
    )
    if r_in:
        lines.append(_perf_row(r_in))
    if cp:
        lines.append(_perf_row(cp))
        r_med = (rp.get("wall_total_ms") or {}).get("median")
        c_med = (cp.get("wall_total_ms") or {}).get("median")
        if r_med and c_med and r_med > 0:
            lines.append(f"\n**E2E Speedup (C++ / Rust)**: `{c_med / r_med:.2f}x`")

    if ab:
        lines.extend(_ab_lines(ab))
    if r_gt:
        lines.extend(_gt_lines(r_gt, c_gt))
    if base:
        lines.extend(
            [
                "",
                "## Baseline Comparison",
                "",
                f"- Baseline git: `{base.get('baseline_git_sha')}` — Speedup: "
                f"`{fmt_num(base.get('speedup_vs_baseline'), 3, 'x')}` | "
                f"RSS Δ: `{fmt_num(base.get('rss_delta_mb'), 2, ' MB')}` | "
                f"Recall Δ: `{fmt_num(base.get('recall_delta'), 4)}`",
            ]
        )

    lines.append("")
    return "\n".join(lines)
