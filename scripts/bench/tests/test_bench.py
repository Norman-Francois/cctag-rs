"""Unit and end-to-end tests for `scripts/bench` dataset generation, parity, and reporting."""

from __future__ import annotations

import json
import os
import stat
from pathlib import Path

import numpy as np
import pytest
from bench.bank import _parse_rust_array, load_bank_signatures
from bench.benchmark import main as bench_main
from bench.generate_dataset import (
    ImageSpec,
    MarkerPlacement,
    build_suite_specs,
    generate_dataset,
    render_image_spec,
)
from bench.metrics import (
    compare_with_baseline,
    evaluate_ab_parity,
    evaluate_engine_against_gt,
    summarize_performance,
)
from bench.oracle_io import (
    DetectedMarkerRecord,
    EngineRun,
    InputItem,
    collect_inputs,
    parse_cpp_output,
    resolve_rust_binary,
)
from bench.report import build_markdown_summary, render_diff_overlays, write_html_report
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]


def test_bank_signatures_match_rust_tables() -> None:
    s3 = load_bank_signatures(3)
    s4 = load_bank_signatures(4)
    assert len(s3) == 32
    assert all(len(row) == 5 for row in s3)
    assert len(s4) == 128
    assert all(len(row) == 7 for row in s4)

    # Verify fallback parser against Rust bank_tables.rs explicitly.
    text = (ROOT / "crates" / "cctag-core" / "src" / "bank_tables.rs").read_text(encoding="utf-8")
    before_four, _ = text.split("pub const ID_FOUR_CROWNS", maxsplit=1)
    _, three_part = before_four.split("pub const ID_THREE_CROWNS", maxsplit=1)
    parsed3 = _parse_rust_array(three_part)
    assert len(parsed3) == 32
    assert parsed3[0] == pytest.approx(s3[0], abs=1e-5)

    with pytest.raises(ValueError):
        load_bank_signatures(5)


def test_render_projective_and_16bit_variants() -> None:
    sigs = load_bank_signatures(3)
    spec_proj = ImageSpec(
        case_id="proj",
        width=320,
        height=320,
        n_crowns=3,
        category="test",
        markers=[
            MarkerPlacement(
                id=5,
                x=160.25,
                y=159.75,
                outer_radius=80.0,
                tilt_deg=45.0,
                rot_deg=30.0,
            )
        ],
    )
    arr_u8, gt = render_image_spec(spec_proj, sigs, base_seed=42)
    assert arr_u8.dtype == np.uint8
    assert arr_u8.shape == (320, 320)
    assert len(gt) == 1
    assert gt[0]["x"] == pytest.approx(160.25, abs=1e-6)
    assert gt[0]["y"] == pytest.approx(159.75, abs=1e-6)

    spec_16 = ImageSpec(
        case_id="bit16",
        width=160,
        height=160,
        n_crowns=3,
        category="test",
        markers=[MarkerPlacement(id=0, x=80.0, y=80.0, outer_radius=50.0)],
        bit_depth=16,
    )
    arr_u16, _ = render_image_spec(spec_16, sigs, base_seed=42)
    assert arr_u16.dtype == np.uint16
    assert int(np.max(arr_u16)) <= 4095


def test_parse_cpp_output_text_and_json() -> None:
    stdout = "\n".join(
        [
            "# info log line ignored",
            "884.78 812.05 0 1",
            "120.5 210.25 -1 -2",
            "300.0 400.0 -1 -3",
            "500.0 600.0 4 -4",
        ]
    )
    recs = parse_cpp_output(stdout)
    assert len(recs) == 4
    assert recs[0].is_reliable and recs[0].id == 0
    assert recs[1].status == "NoSelectedCuts" and recs[1].id is None
    assert recs[2].status == "Rejected"
    assert recs[3].status == "Unidentified" and recs[3].id is None

    json_payload = json.dumps(
        [{"id": 15, "status": 1, "center": {"x": 932.14, "y": 963.59}, "level": 1}]
    )
    recs_j = parse_cpp_output(json_payload)
    assert len(recs_j) == 1
    assert recs_j[0].id == 15
    assert recs_j[0].pyramid_level == 1
    assert recs_j[0].is_reliable


def test_metrics_l0_vs_lgt0_and_baseline_diff(tmp_path: Path) -> None:
    img_path = tmp_path / "sample.png"
    Image.new("L", (200, 200), 255).save(img_path)
    p_str = str(img_path.resolve())
    items = [
        InputItem(
            case_id="sample",
            path=img_path.resolve(),
            n_crowns=3,
            width=200,
            height=200,
            category="sweep_tilt",
            sweep="tilt_deg",
            param_name="tilt_deg",
            param_value=30.0,
            gt_markers=[
                {"id": 0, "x": 50.0, "y": 50.0, "outer_radius": 30.0},
                {"id": 5, "x": 150.0, "y": 150.0, "outer_radius": 30.0},
            ],
        )
    ]

    rust = EngineRun(name="cctag-rs", mode="e2e_cli", wall_runs_ms=[10.0, 12.0], peak_rss_kb=4096)
    rust.per_image_ms[p_str] = [10.0, 12.0]
    rust.detections[p_str] = [
        DetectedMarkerRecord(id=0, x=50.05, y=50.0, status="Reliable", pyramid_level=0),
        DetectedMarkerRecord(id=5, x=150.0, y=150.02, status="Reliable", pyramid_level=1),
    ]

    cpp = EngineRun(name="cpp", mode="e2e_cli", wall_runs_ms=[20.0, 22.0], peak_rss_kb=8192)
    cpp.per_image_ms[p_str] = [20.0, 22.0]
    cpp.detections[p_str] = [
        # Simulate C++ +0.20 px shift on L0, 0.01 px agreement on L1.
        DetectedMarkerRecord(id=0, x=50.25, y=50.0, status="Reliable", pyramid_level=0),
        DetectedMarkerRecord(id=5, x=150.0, y=150.03, status="Reliable", pyramid_level=1),
        DetectedMarkerRecord(id=9, x=20.0, y=20.0, status="Reliable", pyramid_level=0),
    ]

    gt_eval = evaluate_engine_against_gt(items, rust, tolerance_px=1.0)
    assert gt_eval is not None
    assert gt_eval["tp"] == 2
    assert gt_eval["fp"] == 0
    assert gt_eval["fn"] == 0
    assert gt_eval["recall"] == 1.0
    assert "tilt_deg" in gt_eval["sweeps"]

    ab = evaluate_ab_parity(items, rust, cpp, tolerance_px=1.0)
    assert ab["cpp_reliable"] == 3
    assert ab["rust_reliable"] == 2
    assert ab["matched"] == 2
    assert ab["delta_level_0"]["dist"]["median"] == pytest.approx(0.20, abs=1e-4)
    assert ab["delta_level_gt0"]["dist"]["median"] == pytest.approx(0.01, abs=1e-4)
    assert len(ab["discrepancies"]) == 1

    perf_r = summarize_performance(items, rust)
    perf_c = summarize_performance(items, cpp)
    cur_payload = {"environment": {"git_sha": "new"}, "rust_perf": perf_r, "rust_gt": gt_eval}
    old_payload = {
        "environment": {"git_sha": "old"},
        "rust_perf": {**perf_c, "wall_total_ms": {"median": 22.0}},
        "rust_gt": {**gt_eval, "recall": 0.9},
    }
    diff = compare_with_baseline(cur_payload, old_payload)
    assert diff["speedup_vs_baseline"] == pytest.approx(2.0, abs=1e-3)
    assert diff["recall_delta"] == pytest.approx(0.1, abs=1e-6)
    md = build_markdown_summary(
        {**cur_payload, "cpp_perf": perf_c, "ab_parity": ab, "baseline_diff": diff}
    )
    assert "Level 0 (ADR-0035)" in md
    assert "cctag-rs" in md


def test_calibrated_sweeps_quad_and_html_ui(tmp_path: Path) -> None:
    specs = build_suite_specs(suite="sweeps", crowns_list=[3], ids_mode="sample", seed=7)
    assert len(specs) == 66
    assert all(len(s.markers) == 4 for s in specs)
    margin_specs = [s for s in specs if s.category == "sweep_margin"]
    assert all(s.background_kind == "solid" and s.background_value == 0.0 for s in margin_specs)
    assert [s.markers[0].quiet_factor for s in margin_specs] == [1.0, 1.01, 1.03, 1.06, 1.12, 1.25]

    sigs = load_bank_signatures(3)
    margin_tight, gt_tight = render_image_spec(margin_specs[0], sigs, base_seed=7)
    assert margin_tight.shape == (512, 512)
    assert len(gt_tight) == 4

    # Check clean SVG Y-ticks, Non-Reliable column, and category dropdown in HTML report.
    img_path = tmp_path / "m.png"
    Image.fromarray(margin_tight, mode="L").save(img_path)
    p_str = str(img_path.resolve())
    items = [
        InputItem(
            case_id="sweep_margin_c3_01",
            path=img_path.resolve(),
            n_crowns=3,
            width=512,
            height=512,
            category="sweep_margin",
            sweep="margin_ratio",
            param_name="margin_ratio",
            param_value=0.01,
            gt_markers=gt_tight,
        )
    ]
    run = EngineRun(name="cctag-rs", mode="e2e_cli", wall_runs_ms=[15.0], peak_rss_kb=4096)
    run.per_image_ms[p_str] = [15.0]
    run.detections[p_str] = [
        DetectedMarkerRecord(
            id=int(gt_tight[0]["id"]),
            x=float(gt_tight[0]["x"]),
            y=float(gt_tight[0]["y"]),
            status="Reliable",
            pyramid_level=0,
        ),
        DetectedMarkerRecord(id=None, x=10.0, y=10.0, status="NoSelectedCuts", pyramid_level=0),
        DetectedMarkerRecord(id=None, x=20.0, y=20.0, status="Unidentified", pyramid_level=0),
    ]
    gt_eval = evaluate_engine_against_gt(items, run, tolerance_px=2.0)
    assert gt_eval is not None
    payload = {
        "environment": {"cpu_model": "test", "cpu_count": 4, "platform": "linux"},
        "rust_perf": summarize_performance(items, run),
        "rust_gt": gt_eval,
    }
    html_out = tmp_path / "report.html"
    write_html_report(html_out, payload, items, {})
    html_txt = html_out.read_text(encoding="utf-8")
    assert "Non-Reliable" in html_txt
    assert "U:1 NSC:1" in html_txt
    assert 'id="catFilter"' in html_txt
    assert '<option value="sweep_margin">' in html_txt
    assert ">25<" in html_txt and ">50<" in html_txt and ">100<" in html_txt


def test_end_to_end_golden_with_mock_cpp_and_synthetic_quick(tmp_path: Path) -> None:
    try:
        rust_bin = resolve_rust_binary(None)
    except FileNotFoundError:
        pytest.skip("cctag binary not built in target/release or target/debug")

    # 1. Generate synthetic quick suite (3-crown) and benchmark it end-to-end.
    ds_dir = tmp_path / "synth_quick"
    gt_json = generate_dataset(ds_dir, suite="quick", crowns="3", seed=123)
    assert gt_json.is_file()

    out_synth = tmp_path / "out_synth"
    rc = bench_main(
        [
            "--dataset",
            str(gt_json),
            "--rust-bin",
            str(rust_bin),
            "--in-process",
            "--warmup",
            "0",
            "--runs",
            "1",
            "--save-diffs",
            "--save-baseline",
            str(tmp_path / "base.json"),
            "--out-dir",
            str(out_synth),
        ]
    )
    assert rc == 0
    assert (out_synth / "results.json").is_file()
    assert (out_synth / "per_image.csv").is_file()
    assert (out_synth / "summary.md").is_file()
    assert (out_synth / "report.html").is_file()

    res_synth = json.loads((out_synth / "results.json").read_text(encoding="utf-8"))
    assert res_synth["rust_gt"]["recall"] >= 0.85
    assert res_synth["rust_in_process_perf"]["mode"] == "in_process_batch"

    # 2. Test user-dataset A/B parity mode on golden/01.png with a mock ./detection binary.
    mock_cpp = tmp_path / "mock_detection.py"
    mock_cpp.write_text(
        "\n".join(
            [
                "#!/usr/bin/env python3",
                "print('884.78 812.05 0 1')",
                "print('932.14 963.59 15 1')",
                "print('14.88 416.73 16 1')",
                "print('485.82 480.82 19 1')",
                "print('1148.96 885.66 20 1')",
                "print('200.0 200.0 3 1')  # deliberate C++-only entry to exercise diff overlay",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    mock_cpp.chmod(mock_cpp.stat().st_mode | stat.S_IXUSR)

    golden_01 = ROOT / "fixtures" / "golden" / "01.png"
    out_ab = tmp_path / "out_ab"
    rc_ab = bench_main(
        [
            "--input",
            str(golden_01),
            "--rust-bin",
            str(rust_bin),
            "--cpp-bin",
            str(mock_cpp),
            "--warmup",
            "0",
            "--runs",
            "1",
            "--check-determinism",
            "--save-diffs",
            "--compare-baseline",
            str(tmp_path / "base.json"),
            "--out-dir",
            str(out_ab),
        ]
    )
    assert rc_ab == 0
    ab_res = json.loads((out_ab / "results.json").read_text(encoding="utf-8"))
    assert ab_res["ab_parity"]["matched"] == 5
    assert ab_res["ab_parity"]["cpp_reliable"] == 6
    assert (out_ab / "diffs").is_dir()
    assert any((out_ab / "diffs").iterdir())
    assert "Visual Diffs" in (out_ab / "report.html").read_text(encoding="utf-8")
    assert os.path.getsize(out_ab / "report.html") > 1000


def test_seed_independence_and_duplicate_case_ids(tmp_path: Path) -> None:
    sigs = load_bank_signatures(3)
    stress_only = {s.case_id: s for s in build_suite_specs("stress", [3], "critical", 42)}
    standard_all = {s.case_id: s for s in build_suite_specs("standard", [3], "critical", 42)}
    arr_a, _ = render_image_spec(stress_only["stress_textured_bg_c3"], sigs, base_seed=42)
    arr_b, _ = render_image_spec(standard_all["stress_textured_bg_c3"], sigs, base_seed=42)
    assert np.array_equal(arr_a, arr_b)

    # Identical parent/filename across distinct directories must remain uniquely keyed.
    p1 = tmp_path / "cam1" / "01" / "shot.png"
    p2 = tmp_path / "cam2" / "01" / "shot.png"
    p1.parent.mkdir(parents=True)
    p2.parent.mkdir(parents=True)
    Image.new("L", (64, 64), 200).save(p1)
    Image.new("L", (64, 64), 200).save(p2)

    items = collect_inputs(
        dataset=None,
        inputs=[p1, p1, p2],
        from_file=None,
        recursive=False,
        default_crowns=3,
        default_layers=None,
        default_normalize_16bit=False,
    )
    assert len(items) == 2
    assert len({it.case_id for it in items}) == 2

    rust = EngineRun(name="r", mode="e2e_cli")
    cpp = EngineRun(name="c", mode="e2e_cli")
    cpp.detections[str(items[0].path)] = [
        DetectedMarkerRecord(id=0, x=32.0, y=32.0, status="Reliable")
    ]
    cpp.detections[str(items[1].path)] = [
        DetectedMarkerRecord(id=0, x=32.0, y=32.0, status="Reliable")
    ]
    ab = evaluate_ab_parity(items, rust, cpp)
    diffs = render_diff_overlays(items, rust, cpp, None, ab, tmp_path / "diffs")
    assert len(diffs) == 2
    assert len(set(diffs.values())) == 2
