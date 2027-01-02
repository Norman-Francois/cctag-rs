"""Interactive standalone HTML report generator and report bundle orchestrator."""

from __future__ import annotations

import html
import json
from pathlib import Path
from string import Template
from typing import Any

from ..metrics import is_ab_divergence, is_gt_failure
from ..schema import EngineRun, InputItem
from .charts import render_sweep_svg_chart
from .diffs import render_diff_overlays
from .text import build_markdown_summary, fmt_num, fmt_pct, write_csv_report

_TEMPLATE_PATH = Path(__file__).with_name("template.html")


def _build_kpi_cards(payload: dict[str, Any]) -> list[str]:
    rp = payload["rust_perf"]
    cp = payload.get("cpp_perf")
    ab = payload.get("ab_parity")
    r_gt = payload.get("rust_gt")
    r_in = payload.get("rust_in_process_perf")
    base = payload.get("baseline_diff")

    cards: list[str] = []
    r_med = (rp.get("wall_total_ms") or {}).get("median")
    cards.append(
        f'<div class="card"><div class="lbl">Rust Median Wall</div>'
        f'<div class="val">{fmt_num(r_med, 1, " ms")}</div>'
        f'<div class="sub">{fmt_num(rp.get("mpix_per_sec"), 2, " MP/s")} · '
        f"RSS {fmt_num(rp.get('peak_rss_mb'), 1, ' MB')}</div></div>"
    )
    if r_in:
        in_med = (r_in.get("wall_total_ms") or {}).get("median")
        cards.append(
            f'<div class="card"><div class="lbl">Rust In-Process (0 I/O)</div>'
            f'<div class="val">{fmt_num(in_med, 1, " ms")}</div>'
            f'<div class="sub">{fmt_num(r_in.get("mpix_per_sec"), 2, " MP/s")} '
            "pure core</div></div>"
        )
    if cp:
        c_med = (cp.get("wall_total_ms") or {}).get("median")
        sp = f"{c_med / r_med:.2f}x faster" if r_med and c_med and r_med > 0 else "-"
        cards.append(
            f'<div class="card"><div class="lbl">C++ Median Wall</div>'
            f'<div class="val">{fmt_num(c_med, 1, " ms")}</div>'
            f'<div class="sub">{html.escape(sp)} · '
            f"RSS {fmt_num(cp.get('peak_rss_mb'), 1, ' MB')}</div></div>"
        )
    if ab:
        l0 = ab["delta_level_0"]["dist"]["median"]
        lgt = ab["delta_level_gt0"]["dist"]["median"]
        cards.append(
            f'<div class="card"><div class="lbl">A/B Parity vs C++</div>'
            f'<div class="val">{fmt_pct(ab["recall_vs_cpp"])}</div>'
            f'<div class="sub">{ab["matched"]}/{ab["cpp_reliable"]} · '
            f"L0 {fmt_num(l0, 3, 'px')} / L&gt;0 {fmt_num(lgt, 3, 'px')}</div></div>"
        )
    if r_gt:
        cards.append(
            f'<div class="card"><div class="lbl">GT Recall / Err</div>'
            f'<div class="val">{fmt_pct(r_gt["recall"])}</div>'
            f'<div class="sub">Prec {fmt_pct(r_gt["precision"])} · '
            f"Med {fmt_num(r_gt['error_all']['median'], 3, 'px')}</div></div>"
        )
    if base and base.get("speedup_vs_baseline") is not None:
        cards.append(
            f'<div class="card"><div class="lbl">vs Baseline</div>'
            f'<div class="val">{fmt_num(base["speedup_vs_baseline"], 2, "x")}</div>'
            f'<div class="sub">RSS {fmt_num(base["rss_delta_mb"], 1, " MB")} · '
            f"Err Δ {fmt_num(base['gt_median_error_delta_px'], 3, 'px')}</div></div>"
        )
    return cards


def _build_sweep_charts(
    r_gt: dict[str, Any] | None,
    c_gt: dict[str, Any] | None,
) -> list[str]:
    if not (r_gt and r_gt.get("sweeps")):
        return []
    c_sweeps = (c_gt or {}).get("sweeps", {})
    charts: list[str] = []
    for s_name, s_rows in sorted(r_gt["sweeps"].items()):
        c_rows = c_sweeps.get(s_name)
        charts.append(render_sweep_svg_chart(s_name, s_rows, c_rows, "recall", "Recall (%)", True))
        charts.append(
            render_sweep_svg_chart(s_name, s_rows, c_rows, "error", "Median Error (px)", False)
        )
    return charts


def _non_reliable_summary(
    gt_row: dict[str, Any] | None,
    ab_row: dict[str, Any] | None,
) -> str:
    st_counts = (
        gt_row.get("status_counts")
        if gt_row
        else (ab_row.get("rust_status_counts") if ab_row else None)
    )
    if not st_counts:
        return "-"
    parts = [
        f"{lbl}:{int(st_counts[key])}"
        for lbl, key in (("U", "Unidentified"), ("NSC", "NoSelectedCuts"), ("Rej", "Rejected"))
        if int(st_counts.get(key, 0)) > 0
    ]
    return " ".join(parts) if parts else "-"


def _build_breakdown_and_diffs(
    items: list[InputItem],
    payload: dict[str, Any],
    diff_images: dict[str, str],
) -> tuple[list[str], list[str]]:
    rp = payload["rust_perf"]
    cp = payload.get("cpp_perf")
    ab = payload.get("ab_parity")
    r_gt = payload.get("rust_gt")

    table_rows: list[str] = []
    diff_cards: list[str] = []
    for item in items:
        p_str = str(item.path)
        r_ms = (rp.get("per_image", {}).get(p_str) or {}).get("median")
        c_ms = ((cp or {}).get("per_image", {}).get(p_str) or {}).get("median")
        ab_row = (ab or {}).get("per_image", {}).get(p_str)
        gt_row = (r_gt or {}).get("per_image", {}).get(p_str)

        div_flag = is_ab_divergence(ab_row) or is_gt_failure(gt_row)
        status_cls = "bad" if div_flag else "ok"
        non_rel_str = _non_reliable_summary(gt_row, ab_row)

        det_str, err_str = "-", "-"
        if ab_row:
            det_str = (
                f"RS={ab_row['rust_reliable']} / C++={ab_row['cpp_reliable']} "
                f"(M={ab_row['matched']})"
            )
            err_str = fmt_num((ab_row.get("delta_stats") or {}).get("median"), 3, " px")
        elif gt_row:
            det_str = f"TP={gt_row['tp']}/{gt_row['gt_count']} FP={gt_row['fp']}"
            err_str = fmt_num((gt_row.get("error_stats") or {}).get("median"), 3, " px")

        table_rows.append(
            f'<tr data-status="{status_cls}" data-cat="{html.escape(item.category)}">'
            f"<td><code>{html.escape(item.case_id)}</code></td>"
            f"<td>{item.n_crowns}</td>"
            f"<td>{item.width or '-'}x{item.height or '-'}</td>"
            f"<td>{fmt_num(r_ms, 2)}</td>"
            f"<td>{fmt_num(c_ms, 2)}</td>"
            f"<td>{html.escape(det_str)}</td>"
            f"<td>{html.escape(non_rel_str)}</td>"
            f"<td>{html.escape(err_str)}</td>"
            f'<td class="tag {status_cls}">{"DIV" if div_flag else "OK"}</td>'
            "</tr>"
        )

        if p_str in diff_images:
            rel_img = f"diffs/{html.escape(diff_images[p_str])}"
            diff_cards.append(
                f'<div class="diff-card"><h4>{html.escape(item.case_id)}</h4>'
                f"<p>{html.escape(det_str)} · {html.escape(err_str)}</p>"
                f'<img src="{rel_img}" alt="{html.escape(item.case_id)}" loading="lazy" /></div>'
            )

    return table_rows, diff_cards


def write_html_report(
    path: Path,
    payload: dict[str, Any],
    items: list[InputItem],
    diff_images: dict[str, str],
) -> None:
    """Write a standalone, offline interactive HTML benchmark report."""
    env = payload["environment"]
    sweep_charts = _build_sweep_charts(payload.get("rust_gt"), payload.get("cpp_gt"))
    table_rows, diff_cards = _build_breakdown_and_diffs(items, payload, diff_images)
    categories = sorted({item.category for item in items})
    cat_options = "".join(
        f'<option value="{html.escape(c)}">{html.escape(c)}</option>' for c in categories
    )

    sweeps_section = (
        "<h2>Parameter Sweeps (Solid = Rust, Dashed = C++)</h2>"
        f"<div class='charts'>{''.join(sweep_charts)}</div>"
        if sweep_charts
        else ""
    )
    diffs_section = (
        "<h2>Visual Diffs (Green=Match, Blue=Rust-only, Red=C++/Miss, Amber=ID/FP)</h2>"
        f"<div class='diffs'>{''.join(diff_cards)}</div>"
        if diff_cards
        else ""
    )

    tpl = Template(_TEMPLATE_PATH.read_text(encoding="utf-8"))
    doc = tpl.substitute(
        cpu_info=html.escape(str(env.get("cpu_model"))),
        cpu_count=html.escape(str(env.get("cpu_count"))),
        os_info=html.escape(str(env.get("platform"))),
        rust_info=html.escape(str(env.get("rust_version") or "cctag")),
        git_sha=html.escape(str(env.get("git_sha") or "n/a")),
        threads=html.escape(str(env.get("threads"))),
        cards="".join(_build_kpi_cards(payload)),
        sweeps_section=sweeps_section,
        total_items=len(items),
        cat_options=cat_options,
        table_rows="".join(table_rows),
        diffs_section=diffs_section,
    )
    path.write_text(doc, encoding="utf-8")


def write_all_reports(
    out_dir: Path,
    payload: dict[str, Any],
    items: list[InputItem],
    rust: EngineRun,
    cpp: EngineRun | None,
    save_diffs: bool,
) -> dict[str, Path]:
    """Persist JSON, CSV, Markdown, HTML, and optional diff overlays into `out_dir`."""
    out_dir.mkdir(parents=True, exist_ok=True)
    json_path = out_dir / "results.json"
    csv_path = out_dir / "per_image.csv"
    md_path = out_dir / "summary.md"
    html_path = out_dir / "report.html"

    diff_images: dict[str, str] = {}
    if save_diffs:
        diff_images = render_diff_overlays(
            items,
            rust,
            cpp,
            payload.get("rust_gt"),
            payload.get("ab_parity"),
            out_dir / "diffs",
        )

    json_path.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    write_csv_report(
        csv_path,
        items,
        payload["rust_perf"],
        payload.get("cpp_perf"),
        payload.get("rust_gt"),
        payload.get("cpp_gt"),
        payload.get("ab_parity"),
    )
    md_path.write_text(build_markdown_summary(payload), encoding="utf-8")
    write_html_report(html_path, payload, items, diff_images)

    return {
        "json": json_path,
        "csv": csv_path,
        "md": md_path,
        "html": html_path,
    }
