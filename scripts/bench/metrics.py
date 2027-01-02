"""Matching, statistical summaries, A/B parity (L=0 vs L>0), and baseline diffs."""

from __future__ import annotations

import math
import statistics
from collections import defaultdict
from collections.abc import Sequence
from typing import Any

from .schema import (
    ABDiscrepancy,
    ABParity,
    ABPerImage,
    ABThresholdSummary,
    BaselineDiff,
    BenchmarkPayload,
    DetectedMarkerRecord,
    EnginePerf,
    EngineRun,
    ErrorCoordBundle,
    FloatStats,
    GTCategorySummary,
    GTEvaluation,
    GTPerImage,
    GTSweepRow,
    InputItem,
    MatchedPair,
    StatusCounts,
)

DEFAULT_THRESHOLDS_PX = (0.5, 1.0, 2.0, 5.0)
_PointTuple = tuple[int | None, float, float, int | None]


def summarize_floats(values: Sequence[float]) -> FloatStats:
    """Compute count, min, median, mean, iqr, p95, and max cleanly."""
    if not values:
        return {
            "count": 0,
            "min": None,
            "median": None,
            "mean": None,
            "iqr": None,
            "p95": None,
            "max": None,
        }
    s = sorted(values)
    n = len(s)

    def pct(p: float) -> float:
        if n == 1:
            return s[0]
        pos = p * (n - 1)
        lo = int(math.floor(pos))
        hi = min(n - 1, lo + 1)
        frac = pos - lo
        return s[lo] * (1.0 - frac) + s[hi] * frac

    return {
        "count": n,
        "min": round(s[0], 6),
        "median": round(statistics.median(s), 6),
        "mean": round(statistics.fmean(s), 6),
        "iqr": round(pct(0.75) - pct(0.25), 6),
        "p95": round(pct(0.95), 6),
        "max": round(s[-1], 6),
    }


def _coord_bundle(dists: list[float], dxs: list[float], dys: list[float]) -> ErrorCoordBundle:
    return {
        "dist": summarize_floats(dists),
        "dx": summarize_floats(dxs),
        "dy": summarize_floats(dys),
    }


def _split_level_deltas(
    pairs: Sequence[MatchedPair],
) -> tuple[ErrorCoordBundle, ErrorCoordBundle, ErrorCoordBundle]:
    all_d, all_dx, all_dy = [], [], []
    l0_d, l0_dx, l0_dy = [], [], []
    lgt_d, lgt_dx, lgt_dy = [], [], []
    for p in pairs:
        all_d.append(p.dist)
        all_dx.append(p.dx)
        all_dy.append(p.dy)
        if p.pyramid_level == 0:
            l0_d.append(p.dist)
            l0_dx.append(p.dx)
            l0_dy.append(p.dy)
        elif p.pyramid_level is not None and p.pyramid_level > 0:
            lgt_d.append(p.dist)
            lgt_dx.append(p.dx)
            lgt_dy.append(p.dy)
    return (
        _coord_bundle(all_d, all_dx, all_dy),
        _coord_bundle(l0_d, l0_dx, l0_dy),
        _coord_bundle(lgt_d, lgt_dx, lgt_dy),
    )


def _greedy_nearest_match(
    refs: Sequence[_PointTuple],
    cands: Sequence[_PointTuple],
    tolerance_px: float,
    require_same_id: bool,
) -> tuple[list[MatchedPair], set[int], set[int]]:
    """Match reference points to candidate points by ascending Euclidean distance."""
    edges: list[tuple[float, int, int, bool]] = []
    for ri, (r_id, rx, ry, _) in enumerate(refs):
        for ci, (c_id, cx, cy, _) in enumerate(cands):
            same = r_id == c_id and r_id is not None
            if require_same_id and not same:
                continue
            d = math.hypot(cx - rx, cy - ry)
            if d <= tolerance_px:
                edges.append((d, ri, ci, same))
    # Prefer exact ID matches first when distances are comparable, then nearest distance.
    edges.sort(key=lambda e: (not e[3], e[0], e[1], e[2]))

    used_r: set[int] = set()
    used_c: set[int] = set()
    pairs: list[MatchedPair] = []
    for d, ri, ci, same in edges:
        if ri in used_r or ci in used_c:
            continue
        used_r.add(ri)
        used_c.add(ci)
        r_id, rx, ry, r_lvl = refs[ri]
        _, cx, cy, c_lvl = cands[ci]
        lvl = c_lvl if c_lvl is not None else r_lvl
        pairs.append(
            MatchedPair(
                marker_id=r_id,
                ref_x=rx,
                ref_y=ry,
                cand_x=cx,
                cand_y=cy,
                dx=cx - rx,
                dy=cy - ry,
                dist=d,
                pyramid_level=lvl,
                same_id=same,
            )
        )
    return pairs, used_r, used_c


def _status_counts(records: list[DetectedMarkerRecord]) -> StatusCounts:
    counts: StatusCounts = {
        "total": len(records),
        "Reliable": 0,
        "Unidentified": 0,
        "NoSelectedCuts": 0,
        "Rejected": 0,
        "Unknown": 0,
    }
    for r in records:
        if r.status == "Reliable":
            counts["Reliable"] += 1
        elif r.status == "Unidentified":
            counts["Unidentified"] += 1
        elif r.status == "NoSelectedCuts":
            counts["NoSelectedCuts"] += 1
        elif r.status == "Rejected":
            counts["Rejected"] += 1
        else:
            counts["Unknown"] += 1
    return counts


def is_ab_divergence(ab_row: ABPerImage | None) -> bool:
    """Return True when Rust and C++ diverge in count, ID, or center (> 1 px)."""
    if ab_row is None:
        return False
    max_delta = ab_row["delta_stats"]["max"]
    return (
        ab_row["cpp_only"] > 0
        or ab_row["rust_only"] > 0
        or ab_row["id_mismatches"] > 0
        or (max_delta is not None and max_delta > 1.0)
    )


def is_gt_failure(gt_row: GTPerImage | None) -> bool:
    """Return True when ground-truth evaluation recorded misses or false positives."""
    return bool(gt_row is not None and (gt_row["fn"] > 0 or gt_row["fp"] > 0))


def _evaluate_gt_image(
    gt_markers: list[dict[str, Any]],
    recs: list[DetectedMarkerRecord],
    tolerance_px: float,
) -> tuple[GTPerImage, list[MatchedPair]]:
    rel = [r for r in recs if r.is_reliable]
    gt_pts: list[_PointTuple] = [
        (int(m["id"]), float(m["x"]), float(m["y"]), None) for m in gt_markers
    ]
    cand_pts: list[_PointTuple] = [(r.id, r.x, r.y, r.pyramid_level) for r in rel]

    pairs, used_gt, used_c = _greedy_nearest_match(
        gt_pts, cand_pts, tolerance_px, require_same_id=False
    )
    tp_pairs = [p for p in pairs if p.same_id]
    tp = len(tp_pairs)
    wrong_id = len(pairs) - tp
    fp = len(cand_pts) - tp
    fn = len(gt_pts) - tp
    errs = [p.dist for p in tp_pairs]

    recall = tp / len(gt_pts) if gt_pts else (1.0 if fp == 0 else 0.0)
    precision = tp / len(cand_pts) if cand_pts else (1.0 if not gt_pts else 0.0)

    row: GTPerImage = {
        "gt_count": len(gt_pts),
        "reliable_count": len(cand_pts),
        "tp": tp,
        "fp": fp,
        "wrong_id": wrong_id,
        "fn": fn,
        "recall": round(recall, 6),
        "precision": round(precision, 6),
        "error_stats": summarize_floats(errs),
        "status_counts": _status_counts(recs),
        "unmatched_gt": [
            {"id": gt_pts[i][0], "x": gt_pts[i][1], "y": gt_pts[i][2]}
            for i in range(len(gt_pts))
            if i not in used_gt
        ],
        "extra_preds": [
            {"id": cand_pts[i][0], "x": cand_pts[i][1], "y": cand_pts[i][2]}
            for i in range(len(cand_pts))
            if i not in used_c
        ],
    }
    return row, tp_pairs


def evaluate_engine_against_gt(
    items: list[InputItem],
    engine: EngineRun,
    tolerance_px: float = 2.0,
) -> GTEvaluation | None:
    """Evaluate precision, recall, F1, false positives, and subpixel errors against GT."""
    if not any(item.gt_markers is not None for item in items):
        return None

    total_gt = total_tp = total_fp = total_wrong_id = total_fn = 0
    all_tp_pairs: list[MatchedPair] = []
    per_image: dict[str, GTPerImage] = {}
    by_category: dict[str, dict[str, Any]] = defaultdict(
        lambda: {"gt": 0, "tp": 0, "fp": 0, "wrong_id": 0, "fn": 0, "errors": []}
    )
    sweeps: dict[str, dict[str, Any]] = defaultdict(dict)

    for item in items:
        if item.gt_markers is None:
            continue
        p_str = str(item.path)
        row, tp_pairs = _evaluate_gt_image(
            item.gt_markers, engine.detections.get(p_str, []), tolerance_px
        )
        per_image[p_str] = row
        all_tp_pairs.extend(tp_pairs)
        errs = [p.dist for p in tp_pairs]

        total_gt += row["gt_count"]
        total_tp += row["tp"]
        total_fp += row["fp"]
        total_wrong_id += row["wrong_id"]
        total_fn += row["fn"]

        cat_b = by_category[item.category]
        cat_b["gt"] += row["gt_count"]
        cat_b["tp"] += row["tp"]
        cat_b["fp"] += row["fp"]
        cat_b["wrong_id"] += row["wrong_id"]
        cat_b["fn"] += row["fn"]
        cat_b["errors"].extend(errs)

        if item.sweep is not None and item.param_value is not None:
            key = f"{item.n_crowns}c:{item.param_value}"
            bucket = sweeps[item.sweep].setdefault(
                key,
                {
                    "n_crowns": item.n_crowns,
                    "param_name": item.param_name,
                    "param_value": item.param_value,
                    "gt": 0,
                    "tp": 0,
                    "fp": 0,
                    "errors": [],
                },
            )
            bucket["gt"] += row["gt_count"]
            bucket["tp"] += row["tp"]
            bucket["fp"] += row["fp"]
            bucket["errors"].extend(errs)

    precision_all = (
        total_tp / (total_tp + total_fp)
        if (total_tp + total_fp) > 0
        else (1.0 if total_gt == 0 else 0.0)
    )
    recall_all = total_tp / total_gt if total_gt > 0 else 1.0
    f1_all = (
        2.0 * precision_all * recall_all / (precision_all + recall_all)
        if (precision_all + recall_all) > 0
        else 0.0
    )
    all_b, l0_b, lgt_b = _split_level_deltas(all_tp_pairs)

    cat_summary: dict[str, GTCategorySummary] = {
        cat: {
            "gt": b["gt"],
            "tp": b["tp"],
            "fp": b["fp"],
            "wrong_id": b["wrong_id"],
            "fn": b["fn"],
            "recall": round(b["tp"] / b["gt"], 6) if b["gt"] > 0 else 1.0,
            "precision": (
                round(b["tp"] / (b["tp"] + b["fp"]), 6) if (b["tp"] + b["fp"]) > 0 else 1.0
            ),
            "error_stats": summarize_floats(b["errors"]),
        }
        for cat, b in sorted(by_category.items())
    }

    sweep_summary: dict[str, list[GTSweepRow]] = {}
    for sweep_name, pts in sorted(sweeps.items()):
        rows: list[GTSweepRow] = [
            {
                "n_crowns": entry["n_crowns"],
                "param_name": entry["param_name"],
                "param_value": entry["param_value"],
                "gt": entry["gt"],
                "tp": entry["tp"],
                "fp": entry["fp"],
                "recall": round(entry["tp"] / entry["gt"], 6) if entry["gt"] > 0 else 1.0,
                "error_stats": summarize_floats(entry["errors"]),
            }
            for entry in pts.values()
        ]
        rows.sort(
            key=lambda r: (
                int(r["n_crowns"]),
                float(r["param_value"]) if isinstance(r["param_value"], (int, float)) else 0.0,
            )
        )
        sweep_summary[sweep_name] = rows

    return {
        "tolerance_px": tolerance_px,
        "gt_markers": total_gt,
        "tp": total_tp,
        "fp": total_fp,
        "wrong_id": total_wrong_id,
        "fn": total_fn,
        "precision": round(precision_all, 6),
        "recall": round(recall_all, 6),
        "f1": round(f1_all, 6),
        "error_all": all_b["dist"],
        "error_level_0": l0_b["dist"],
        "error_level_gt0": lgt_b["dist"],
        "by_category": cat_summary,
        "sweeps": sweep_summary,
        "per_image": per_image,
    }


def _evaluate_ab_image(
    item: InputItem,
    cpp_recs: list[DetectedMarkerRecord],
    rust_recs: list[DetectedMarkerRecord],
    tolerance_px: float,
    thresholds_px: tuple[float, ...],
) -> tuple[ABPerImage, list[MatchedPair], dict[float, int], ABDiscrepancy | None]:
    cpp_rel = [r for r in cpp_recs if r.is_reliable]
    rust_rel = [r for r in rust_recs if r.is_reliable]
    cpp_pts: list[_PointTuple] = [(r.id, r.x, r.y, r.pyramid_level) for r in cpp_rel]
    rust_pts: list[_PointTuple] = [(r.id, r.x, r.y, r.pyramid_level) for r in rust_rel]

    thr_counts = {
        thr: len(_greedy_nearest_match(cpp_pts, rust_pts, thr, require_same_id=True)[0])
        for thr in thresholds_px
    }
    pairs, used_cpp, used_rust = _greedy_nearest_match(
        cpp_pts, rust_pts, tolerance_px, require_same_id=False
    )
    same_pairs = [p for p in pairs if p.same_id]
    mismatch_pairs = [p for p in pairs if not p.same_id]
    cpp_only = [cpp_pts[i] for i in range(len(cpp_pts)) if i not in used_cpp]
    rust_only = [rust_pts[i] for i in range(len(rust_pts)) if i not in used_rust]

    cpp_only_pts = [{"id": pt[0], "x": round(pt[1], 2), "y": round(pt[2], 2)} for pt in cpp_only]
    rust_only_pts = [{"id": pt[0], "x": round(pt[1], 2), "y": round(pt[2], 2)} for pt in rust_only]
    delta_stats = summarize_floats([p.dist for p in same_pairs])

    row: ABPerImage = {
        "cpp_reliable": len(cpp_rel),
        "rust_reliable": len(rust_rel),
        "matched": len(same_pairs),
        "id_mismatches": len(mismatch_pairs),
        "cpp_only": len(cpp_only),
        "rust_only": len(rust_only),
        "delta_stats": delta_stats,
        "cpp_status_counts": _status_counts(cpp_recs),
        "rust_status_counts": _status_counts(rust_recs),
        "pairs": [
            {
                "id": p.marker_id,
                "x": p.cand_x,
                "y": p.cand_y,
                "dx": p.dx,
                "dy": p.dy,
                "dist": p.dist,
                "level": p.pyramid_level,
                "same_id": p.same_id,
            }
            for p in pairs
        ],
        "cpp_only_pts": cpp_only_pts,
        "rust_only_pts": rust_only_pts,
    }

    discrepancy: ABDiscrepancy | None = None
    if is_ab_divergence(row):
        max_delta = delta_stats["max"] or 0.0
        discrepancy = {
            "case_id": item.case_id,
            "path": str(item.path),
            "cpp_reliable": len(cpp_rel),
            "rust_reliable": len(rust_rel),
            "matched": len(same_pairs),
            "id_mismatches": len(mismatch_pairs),
            "cpp_only": len(cpp_only),
            "rust_only": len(rust_only),
            "max_delta_px": round(float(max_delta), 4),
            "details": {
                "cpp_only_pts": cpp_only_pts,
                "rust_only_pts": rust_only_pts,
                "id_mismatch_pts": [
                    {"x": round(p.cand_x, 2), "y": round(p.cand_y, 2), "dist": round(p.dist, 3)}
                    for p in mismatch_pairs
                ],
            },
        }
    return row, same_pairs, thr_counts, discrepancy


def evaluate_ab_parity(
    items: list[InputItem],
    rust: EngineRun,
    cpp: EngineRun,
    tolerance_px: float = 2.0,
    thresholds_px: tuple[float, ...] = DEFAULT_THRESHOLDS_PX,
) -> ABParity:
    """Compare Rust detections directly against C++ `./detection` across `items`."""
    total_cpp = total_rust = matched_same_id = id_mismatches = 0
    threshold_hits = {str(t): 0 for t in thresholds_px}
    all_same_pairs: list[MatchedPair] = []
    per_image: dict[str, ABPerImage] = {}
    discrepancies: list[ABDiscrepancy] = []

    for item in items:
        p_str = str(item.path)
        row, same_pairs, thr_counts, disc = _evaluate_ab_image(
            item,
            cpp.detections.get(p_str, []),
            rust.detections.get(p_str, []),
            tolerance_px,
            thresholds_px,
        )
        per_image[p_str] = row
        all_same_pairs.extend(same_pairs)
        total_cpp += row["cpp_reliable"]
        total_rust += row["rust_reliable"]
        matched_same_id += row["matched"]
        id_mismatches += row["id_mismatches"]
        for thr, cnt in thr_counts.items():
            threshold_hits[str(thr)] += cnt
        if disc is not None:
            discrepancies.append(disc)

    recall_vs_cpp = matched_same_id / total_cpp if total_cpp > 0 else 1.0
    precision_vs_cpp = (
        matched_same_id / total_rust if total_rust > 0 else (1.0 if total_cpp == 0 else 0.0)
    )
    threshold_rates: dict[str, ABThresholdSummary] = {
        thr: {
            "matched": hit,
            "recall_vs_cpp": round(hit / total_cpp, 6) if total_cpp > 0 else 1.0,
            "precision_vs_cpp": round(hit / total_rust, 6) if total_rust > 0 else 1.0,
        }
        for thr, hit in threshold_hits.items()
    }
    delta_all, delta_l0, delta_lgt0 = _split_level_deltas(all_same_pairs)

    return {
        "tolerance_px": tolerance_px,
        "cpp_reliable": total_cpp,
        "rust_reliable": total_rust,
        "matched": matched_same_id,
        "id_mismatches": id_mismatches,
        "recall_vs_cpp": round(recall_vs_cpp, 6),
        "precision_vs_cpp": round(precision_vs_cpp, 6),
        "thresholds": threshold_rates,
        "delta_all": delta_all,
        "delta_level_0": delta_l0,
        "delta_level_gt0": delta_lgt0,
        "discrepancies": discrepancies,
        "per_image": per_image,
    }


def summarize_performance(items: list[InputItem], engine: EngineRun) -> EnginePerf:
    """Summarize total latency, per-image latency, throughput in MP/s, and peak RSS."""
    total_mpix = sum(
        ((it.width or 0) * (it.height or 0)) / 1_000_000.0
        for it in items
        if it.width is not None and it.height is not None
    )
    wall_stats = summarize_floats(engine.wall_runs_ms)
    per_image_medians: list[float] = []
    per_image_summary: dict[str, FloatStats] = {}
    for item in items:
        p_str = str(item.path)
        st = summarize_floats(engine.per_image_ms.get(p_str, []))
        per_image_summary[p_str] = st
        if st["median"] is not None:
            per_image_medians.append(float(st["median"]))

    median_total_ms = wall_stats["median"]
    mpix_per_sec = (
        round(total_mpix / (float(median_total_ms) / 1000.0), 3)
        if median_total_ms and float(median_total_ms) > 0.0 and total_mpix > 0.0
        else None
    )
    total_reliable = sum(
        sum(1 for r in recs if r.is_reliable) for recs in engine.detections.values()
    )
    return {
        "name": engine.name,
        "mode": engine.mode,
        "image_count": len(items),
        "error_count": len(engine.errors),
        "total_reliable": total_reliable,
        "total_mpix": round(total_mpix, 3),
        "mpix_per_sec": mpix_per_sec,
        "peak_rss_mb": (
            round(engine.peak_rss_kb / 1024.0, 2) if engine.peak_rss_kb is not None else None
        ),
        "wall_total_ms": wall_stats,
        "per_image_median_ms": summarize_floats(per_image_medians),
        "per_image": per_image_summary,
    }


def compare_with_baseline(
    current: BenchmarkPayload | dict[str, Any],
    baseline: dict[str, Any],
) -> BaselineDiff:
    """Compare current Rust metrics against a saved baseline `results.json`."""
    cur_perf = current.get("rust_perf", {})
    base_perf = baseline.get("rust_perf", {})
    cur_ms = (cur_perf.get("wall_total_ms") or {}).get("median")
    base_ms = (base_perf.get("wall_total_ms") or {}).get("median")
    speedup = round(base_ms / cur_ms, 4) if cur_ms and base_ms and cur_ms > 0 else None

    cur_rss = cur_perf.get("peak_rss_mb")
    base_rss = base_perf.get("peak_rss_mb")
    rss_delta_mb = (
        round(cur_rss - base_rss, 2) if cur_rss is not None and base_rss is not None else None
    )

    cur_gt = current.get("rust_gt") or {}
    base_gt = baseline.get("rust_gt") or {}
    recall_delta = (
        round(cur_gt["recall"] - base_gt["recall"], 6)
        if "recall" in cur_gt and "recall" in base_gt
        else None
    )
    precision_delta = (
        round(cur_gt["precision"] - base_gt["precision"], 6)
        if "precision" in cur_gt and "precision" in base_gt
        else None
    )
    cur_err = (cur_gt.get("error_all") or {}).get("median")
    base_err = (base_gt.get("error_all") or {}).get("median")
    err_delta_px = (
        round(cur_err - base_err, 5) if cur_err is not None and base_err is not None else None
    )

    return {
        "baseline_git_sha": (baseline.get("environment") or {}).get("git_sha"),
        "baseline_wall_median_ms": base_ms,
        "current_wall_median_ms": cur_ms,
        "speedup_vs_baseline": speedup,
        "rss_delta_mb": rss_delta_mb,
        "recall_delta": recall_delta,
        "precision_delta": precision_delta,
        "gt_median_error_delta_px": err_delta_px,
    }
