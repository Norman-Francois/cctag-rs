#!/usr/bin/env python3
"""User-facing benchmark & A/B parity runner for cctag-rs vs alicevision/CCTag.

Supports benchmarking on arbitrary user image folders (`-i`, `--from-file`) as
well as synthetic ground-truth stress suites (`--dataset` or `--suite`).
Outputs terminal Markdown summary plus JSON, CSV, and an interactive HTML
report with parameter-sweep curves and side-by-side visual diffs.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
from pathlib import Path
from typing import Any, cast

if __package__ in (None, ""):  # pragma: no cover - direct script execution
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from bench.generate_dataset import generate_dataset
    from bench.metrics import (
        compare_with_baseline,
        evaluate_ab_parity,
        evaluate_engine_against_gt,
        summarize_performance,
    )
    from bench.oracle_io import (
        collect_environment_metadata,
        collect_inputs,
        resolve_rust_binary,
        run_cpp_oracle,
        run_rust_cli,
        run_rust_python_in_process,
    )
    from bench.reports import build_markdown_summary, write_all_reports
    from bench.schema import BenchmarkPayload, EngineRun, InputItem
else:
    from .generate_dataset import generate_dataset
    from .metrics import (
        compare_with_baseline,
        evaluate_ab_parity,
        evaluate_engine_against_gt,
        summarize_performance,
    )
    from .oracle_io import (
        collect_environment_metadata,
        collect_inputs,
        resolve_rust_binary,
        run_cpp_oracle,
        run_rust_cli,
        run_rust_python_in_process,
    )
    from .reports import build_markdown_summary, write_all_reports
    from .schema import BenchmarkPayload, EngineRun, InputItem


def _verify_determinism(
    items: list[InputItem],
    rust_bin: Path,
    preset: str,
    config: Path | None,
    single_image_mode: bool,
) -> tuple[bool, list[str]]:
    """Verify Rust `-j 1` vs `-j 4` determinism on every image in `items`."""
    seq = run_rust_cli(
        items,
        rust_bin,
        preset=preset,
        config=config,
        threads=1,
        warmup=0,
        runs=1,
        single_image_mode=single_image_mode,
    )
    par = run_rust_cli(
        items,
        rust_bin,
        preset=preset,
        config=config,
        threads=4,
        warmup=0,
        runs=1,
        single_image_mode=single_image_mode,
    )
    mismatches = [
        item.case_id
        for item in items
        if seq.detections.get(str(item.path)) != par.detections.get(str(item.path))
    ]
    return not mismatches, mismatches


def _parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    src = parser.add_argument_group("input selection")
    src.add_argument("-i", "--input", nargs="+", type=Path, default=[], help="Images or folders.")
    src.add_argument("--from-file", type=Path, help="Text file listing image paths.")
    src.add_argument("--recursive", action="store_true", help="Recurse into subdirectories.")
    src.add_argument(
        "--dataset", type=Path, help="Directory or ground_truth.json from generate_dataset.py."
    )
    src.add_argument(
        "--suite",
        choices=["quick", "standard", "sweeps", "stress", "false-positives", "scaling", "all"],
        help="Generate a synthetic suite inside <out-dir>/dataset and benchmark it immediately.",
    )
    src.add_argument(
        "--crowns-suite",
        choices=["3", "4", "both"],
        default="both",
        help="Crown families when using --suite (default: both).",
    )

    eng = parser.add_argument_group("detectors & configuration")
    eng.add_argument("--rust-bin", type=Path, help="Path to Rust `cctag` binary.")
    eng.add_argument(
        "--cpp-bin", type=Path, help="Path to upstream `alicevision/CCTag` `./detection`."
    )
    eng.add_argument(
        "--cpp-args",
        default="-n {n_crowns} -i {image}",
        help="Argument template passed to --cpp-bin (default: '-n {n_crowns} -i {image}').",
    )
    eng.add_argument(
        "--in-process",
        action="store_true",
        help="Also measure pure in-RAM detection latency via `import cctag` (0 disk I/O).",
    )
    eng.add_argument(
        "-n",
        "--n-crowns",
        type=int,
        default=3,
        choices=[3, 4],
        help="Default crowns for user images.",
    )
    eng.add_argument("--layers", type=int, help="Override number of pyramid layers.")
    eng.add_argument(
        "--preset",
        choices=["default", "low-contrast", "large-markers", "low-memory", "localize-only"],
        default="default",
        help="Built-in `cctag` preset.",
    )
    eng.add_argument("--config", type=Path, help="Optional JSON Params override for `cctag`.")
    eng.add_argument(
        "--normalize-16bit", action="store_true", help="Normalize 16-bit user images to 8-bit."
    )
    eng.add_argument("-j", "--threads", type=int, help="CPU thread count (1 = sequential).")

    run = parser.add_argument_group("benchmark protocol & reporting")
    run.add_argument("--warmup", type=int, default=1, help="Warmup iterations (default: 1).")
    run.add_argument("--runs", type=int, default=3, help="Measured runs (default: 3).")
    run.add_argument(
        "--tolerance",
        type=float,
        default=2.0,
        help="Center matching tolerance in px (default: 2.0).",
    )
    run.add_argument(
        "--single-cli", action="store_true", help="Use single-image CLI mode when input count == 1."
    )
    run.add_argument(
        "--check-determinism", action="store_true", help="Verify `-j 1` == `-j 4` bit-for-bit."
    )
    run.add_argument(
        "--save-diffs",
        action="store_true",
        help="Render annotated visual diff PNGs for divergences.",
    )
    run.add_argument(
        "--out-dir", type=Path, default=Path("bench_results"), help="Report output directory."
    )
    run.add_argument(
        "--save-baseline", type=Path, help="Also save results JSON to this baseline path."
    )
    run.add_argument(
        "--compare-baseline",
        type=Path,
        help="Compare Rust metrics against a previous results JSON.",
    )
    return parser.parse_args(argv)


def _evaluate_payload(
    args: argparse.Namespace,
    env_meta: Any,
    items: list[InputItem],
    rust_run: EngineRun,
    rust_in_proc: EngineRun | None,
    cpp_run: EngineRun | None,
) -> BenchmarkPayload:
    payload: BenchmarkPayload = {
        "schema_version": 1,
        "environment": env_meta,
        "rust_perf": summarize_performance(items, rust_run),
        "rust_in_process_perf": (
            summarize_performance(items, rust_in_proc) if rust_in_proc is not None else None
        ),
        "cpp_perf": summarize_performance(items, cpp_run) if cpp_run is not None else None,
        "rust_gt": evaluate_engine_against_gt(items, rust_run, tolerance_px=args.tolerance),
        "cpp_gt": (
            evaluate_engine_against_gt(items, cpp_run, tolerance_px=args.tolerance)
            if cpp_run is not None
            else None
        ),
        "ab_parity": (
            evaluate_ab_parity(items, rust_run, cpp_run, tolerance_px=args.tolerance)
            if cpp_run is not None
            else None
        ),
    }
    if args.compare_baseline is not None:
        baseline = json.loads(args.compare_baseline.read_text(encoding="utf-8"))
        payload["baseline_diff"] = compare_with_baseline(payload, baseline)
    return payload


def main(argv: list[str] | None = None) -> int:
    args = _parse_args(argv)
    dataset_path = args.dataset
    if args.suite is not None:
        dataset_path = generate_dataset(
            args.out_dir / "dataset", suite=args.suite, crowns=args.crowns_suite
        )

    if dataset_path is None and not args.input and args.from_file is None:
        print("Error: specify --input, --from-file, --dataset, or --suite.", file=sys.stderr)
        return 2

    items = collect_inputs(
        dataset=dataset_path,
        inputs=args.input,
        from_file=args.from_file,
        recursive=args.recursive,
        default_crowns=args.n_crowns,
        default_layers=args.layers,
        default_normalize_16bit=args.normalize_16bit,
    )
    if not items:
        print("Error: no images matched the provided inputs.", file=sys.stderr)
        return 2

    rust_bin = resolve_rust_binary(args.rust_bin)
    env_meta = collect_environment_metadata(rust_bin, args.cpp_bin, args.threads)

    if args.check_determinism:
        det_ok, det_diffs = _verify_determinism(
            items, rust_bin, args.preset, args.config, args.single_cli
        )
        if not det_ok:
            print(f"Determinism check FAILED on: {det_diffs}", file=sys.stderr)
            return 1

    rust_run = run_rust_cli(
        items,
        rust_bin,
        preset=args.preset,
        config=args.config,
        threads=args.threads,
        warmup=args.warmup,
        runs=args.runs,
        single_image_mode=args.single_cli,
    )
    rust_in_proc = (
        run_rust_python_in_process(
            items,
            preset=args.preset,
            config=args.config,
            threads=args.threads,
            warmup=args.warmup,
            runs=args.runs,
        )
        if args.in_process
        else None
    )
    cpp_run = (
        run_cpp_oracle(
            items, args.cpp_bin, cpp_args=args.cpp_args, warmup=args.warmup, runs=args.runs
        )
        if args.cpp_bin is not None
        else None
    )

    payload = _evaluate_payload(args, env_meta, items, rust_run, rust_in_proc, cpp_run)
    payload_dict = cast(dict[str, Any], payload)
    written = write_all_reports(
        args.out_dir, payload_dict, items, rust_run, cpp_run, save_diffs=args.save_diffs
    )
    if args.save_baseline is not None:
        args.save_baseline.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(written["json"], args.save_baseline)

    print(build_markdown_summary(payload_dict))
    print(f"Reports written to: {args.out_dir.resolve()} (open {written['html'].name})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
