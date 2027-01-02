"""Runners, input collection, and output parsers for cctag-rs and C++ CCTag."""

from __future__ import annotations

__all__ = [
    "DetectedMarkerRecord",
    "EngineRun",
    "InputItem",
    "collect_environment_metadata",
    "collect_inputs",
    "parse_cpp_output",
    "parse_rust_marker_dict",
    "resolve_rust_binary",
    "run_cpp_oracle",
    "run_rust_cli",
    "run_rust_python_in_process",
]

import json
import os
import platform
import resource
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path
from typing import Any

from .schema import DetectedMarkerRecord, EngineRun, EnvMetadata, InputItem

IMAGE_EXTENSIONS = {".png", ".jpg", ".jpeg", ".bmp", ".tif", ".tiff"}
ROOT = Path(__file__).resolve().parents[2]


def resolve_rust_binary(explicit: Path | None) -> Path:
    """Locate the `cctag` binary, preferring target/release/cctag then PATH."""
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"Rust binary not found: {explicit}")
        return explicit
    for candidate in (
        ROOT / "target" / "release" / "cctag",
        ROOT / "target" / "debug" / "cctag",
    ):
        if candidate.is_file():
            return candidate
    found = shutil.which("cctag")
    if found:
        return Path(found)
    raise FileNotFoundError(
        "Could not locate `cctag` binary. Build it with `cargo build --release -p cctag-cli` "
        "or pass --rust-bin."
    )


def _cpu_model() -> str:
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.is_file():
        for line in cpuinfo.read_text(encoding="utf-8", errors="ignore").splitlines():
            if line.lower().startswith("model name") and ":" in line:
                return line.split(":", 1)[1].strip()
    return platform.processor() or "unknown"


def _cmd_version(cmd: list[str]) -> str | None:
    try:
        out = subprocess.check_output(cmd, text=True, stderr=subprocess.STDOUT, timeout=5)
        first = out.strip().splitlines()
        return first[0] if first else None
    except (OSError, subprocess.SubprocessError):
        return None


def collect_environment_metadata(
    rust_bin: Path | None,
    cpp_bin: Path | None,
    threads: int | None,
) -> EnvMetadata:
    """Capture host, toolchain, and binary metadata for reproducible reports."""
    return {
        "platform": platform.platform(),
        "machine": platform.machine(),
        "cpu_model": _cpu_model(),
        "cpu_count": os.cpu_count(),
        "python": platform.python_version(),
        "rustc": _cmd_version(["rustc", "--version"]),
        "git_sha": _cmd_version(["git", "-C", str(ROOT), "rev-parse", "--short", "HEAD"]),
        "rust_bin": str(rust_bin) if rust_bin else None,
        "rust_version": _cmd_version([str(rust_bin), "--version"]) if rust_bin else None,
        "cpp_bin": str(cpp_bin) if cpp_bin else None,
        "threads": threads if threads is not None else "auto",
    }


def _probe_image_dims(path: Path) -> tuple[int | None, int | None]:
    try:
        from PIL import Image

        with Image.open(path) as im:
            return int(im.width), int(im.height)
    except Exception:
        return None, None


def _collect_manifest_items(
    dataset: Path,
    default_crowns: int,
    default_layers: int | None,
    default_normalize_16bit: bool,
) -> list[InputItem]:
    manifest_path = dataset / "ground_truth.json" if dataset.is_dir() else dataset
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    base_dir = manifest_path.parent
    items: list[InputItem] = []
    for idx, entry in enumerate(manifest.get("images", [])):
        rec_layers = entry.get("recommended_layers")
        layers = (
            int(rec_layers) if default_layers is None and rec_layers is not None else default_layers
        )
        items.append(
            InputItem(
                case_id=str(entry.get("id", f"img_{idx:04d}")),
                path=(base_dir / entry["path"]).resolve(),
                n_crowns=int(entry.get("n_crowns", default_crowns)),
                layers=layers,
                normalize_16bit=bool(entry.get("normalize_16bit", default_normalize_16bit)),
                width=entry.get("width"),
                height=entry.get("height"),
                category=str(entry.get("category", "synthetic")),
                sweep=entry.get("sweep"),
                param_name=entry.get("param_name"),
                param_value=entry.get("param_value"),
                gt_markers=entry.get("markers", []),
            )
        )
    return items


def _collect_user_items(
    inputs: list[Path],
    from_file: Path | None,
    recursive: bool,
    default_crowns: int,
    default_layers: int | None,
    default_normalize_16bit: bool,
) -> list[InputItem]:
    raw_paths: list[Path] = list(inputs)
    if from_file is not None:
        for line in from_file.read_text(encoding="utf-8").splitlines():
            trimmed = line.strip()
            if trimmed and not trimmed.startswith("#"):
                raw_paths.append(Path(trimmed))

    files: list[Path] = []
    for p in raw_paths:
        if p.is_dir():
            candidates = p.rglob("*") if recursive else p.glob("*")
            files.extend(
                c.resolve()
                for c in sorted(candidates)
                if c.is_file() and c.suffix.lower() in IMAGE_EXTENSIONS
            )
        elif p.is_file():
            files.append(p.resolve())
        else:
            raise FileNotFoundError(f"Input path does not exist: {p}")

    unique_files = sorted(set(files))
    used_ids: set[str] = set()
    items: list[InputItem] = []
    for p in unique_files:
        base_id = p.stem if len(unique_files) == 1 else f"{p.parent.name}/{p.name}"
        case_id = base_id
        suffix = 2
        while case_id in used_ids:
            case_id = f"{base_id}#{suffix}"
            suffix += 1
        used_ids.add(case_id)
        w, h = _probe_image_dims(p)
        items.append(
            InputItem(
                case_id=case_id,
                path=p,
                n_crowns=default_crowns,
                layers=default_layers,
                normalize_16bit=default_normalize_16bit,
                width=w,
                height=h,
                category="user",
            )
        )
    return items


def collect_inputs(
    dataset: Path | None,
    inputs: list[Path],
    from_file: Path | None,
    recursive: bool,
    default_crowns: int,
    default_layers: int | None,
    default_normalize_16bit: bool,
) -> list[InputItem]:
    """Collect benchmark images from `ground_truth.json`, files/dirs, or a path list."""
    if dataset is not None:
        return _collect_manifest_items(
            dataset, default_crowns, default_layers, default_normalize_16bit
        )
    return _collect_user_items(
        inputs,
        from_file,
        recursive,
        default_crowns,
        default_layers,
        default_normalize_16bit,
    )


def _map_cpp_status(code: int) -> str:
    return {1: "Reliable", -2: "NoSelectedCuts", -3: "Rejected", -4: "Unidentified"}.get(
        code, "Unknown"
    )


def _parse_cpp_json(payload: Any) -> list[DetectedMarkerRecord]:
    entries = payload.get("markers", []) if isinstance(payload, dict) else payload
    records: list[DetectedMarkerRecord] = []
    for m in entries:
        center = m.get("center", {})
        raw_st = m.get("status")
        st_name = _map_cpp_status(raw_st) if isinstance(raw_st, int) else str(raw_st or "Unknown")
        raw_code = raw_st if isinstance(raw_st, int) else None
        ellipses = m.get("ellipses") or []
        outer = ellipses[-1] if ellipses else None
        raw_id = m.get("id")
        marker_id = None if raw_id is None or int(raw_id) < 0 else int(raw_id)
        records.append(
            DetectedMarkerRecord(
                id=marker_id if st_name == "Reliable" else None,
                x=float(center.get("x", m.get("x", 0.0))),
                y=float(center.get("y", m.get("y", 0.0))),
                status=st_name,
                raw_status=raw_code,
                pyramid_level=(int(m["level"]) if m.get("level") is not None else None),
                quality=(float(m["quality"]) if m.get("quality") is not None else None),
                outer_a=(float(outer["a"]) if outer and outer.get("a") is not None else None),
                outer_b=(float(outer["b"]) if outer and outer.get("b") is not None else None),
                outer_angle=(
                    float(outer["angle"]) if outer and outer.get("angle") is not None else None
                ),
            )
        )
    return records


def parse_cpp_output(text: str) -> list[DetectedMarkerRecord]:
    """Parse upstream `./detection` stdout (`x y id status`) or JSON oracle output."""
    stripped = text.strip()
    if stripped.startswith(("[", "{")):
        return _parse_cpp_json(json.loads(stripped))

    lines_out: list[DetectedMarkerRecord] = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) != 4:
            continue
        try:
            x, y, raw_id_f, raw_st_f = (float(tok) for tok in parts)
        except ValueError:
            continue
        st_code = int(raw_st_f)
        id_int = int(raw_id_f)
        lines_out.append(
            DetectedMarkerRecord(
                id=(id_int if st_code == 1 and id_int >= 0 else None),
                x=x,
                y=y,
                status=_map_cpp_status(st_code),
                raw_status=st_code,
            )
        )
    return lines_out


def parse_rust_marker_dict(m: dict[str, Any]) -> DetectedMarkerRecord:
    """Parse one `DetectedMarker` JSON object emitted by `cctag-cli`."""
    center = m.get("center", {})
    ellipses = m.get("ellipses") or []
    outer = ellipses[-1] if ellipses else None
    raw_id = m.get("id")
    return DetectedMarkerRecord(
        id=int(raw_id) if raw_id is not None else None,
        x=float(center.get("x", 0.0)),
        y=float(center.get("y", 0.0)),
        status=str(m.get("status", "Unknown")),
        pyramid_level=(int(m["pyramid_level"]) if m.get("pyramid_level") is not None else None),
        quality=(float(m["quality"]) if m.get("quality") is not None else None),
        outer_a=(float(outer["a"]) if outer and outer.get("a") is not None else None),
        outer_b=(float(outer["b"]) if outer and outer.get("b") is not None else None),
        outer_angle=(float(outer["angle"]) if outer and outer.get("angle") is not None else None),
    )


def _exec_timed(cmd: list[str], *, allow_rc_2: bool) -> tuple[str, str, float]:
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True)
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    allowed = (0, 2) if allow_rc_2 else (0,)
    if proc.returncode not in allowed:
        raise RuntimeError(
            f"Command failed ({proc.returncode}): {' '.join(cmd)}\n{proc.stderr.strip()}"
        )
    return proc.stdout, proc.stderr, elapsed_ms


def _run_with_rss(
    cmd: list[str], *, allow_rc_2: bool = False
) -> tuple[str, str, float, int | None]:
    """Run subprocess, measuring wall time (ms) and peak RSS (KB) via `/usr/bin/time`."""
    time_bin = Path("/usr/bin/time")
    if sys.platform.startswith("linux") and time_bin.is_file():
        with tempfile.NamedTemporaryFile(mode="w+", suffix=".rss", delete=True) as tf:
            stdout, stderr, elapsed_ms = _exec_timed(
                [str(time_bin), "-f", "%M", "-o", tf.name, *cmd],
                allow_rc_2=allow_rc_2,
            )
            tf.seek(0)
            lines = tf.read().strip().splitlines()
            try:
                return stdout, stderr, elapsed_ms, int(lines[-1]) if lines else None
            except ValueError:
                return stdout, stderr, elapsed_ms, None

    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    stdout, stderr, elapsed_ms = _exec_timed(cmd, allow_rc_2=allow_rc_2)
    after = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    # RUSAGE_CHILDREN tracks cumulative peak; only report if this call raised the high-water mark.
    if after > before and after > 0:
        rss_kb = int(after // 1024) if sys.platform == "darwin" else int(after)
        return stdout, stderr, elapsed_ms, rss_kb
    return stdout, stderr, elapsed_ms, None


def _build_rust_cli_cmd(
    rust_bin: Path,
    list_or_img: Path,
    use_single: bool,
    n_crowns: int,
    layers: int | None,
    norm16: bool,
    preset: str,
    config: Path | None,
    threads: int | None,
) -> list[str]:
    cmd = [str(rust_bin), "detect"]
    cmd.extend(["-i", str(list_or_img)] if use_single else ["--from-file", str(list_or_img)])
    cmd.extend(["-n", str(n_crowns), "--json", "--all", "--quiet"])
    if preset != "default":
        cmd.extend(["--preset", preset])
    if config is not None:
        cmd.extend(["--config", str(config)])
    if layers is not None:
        cmd.extend(["--layers", str(layers)])
    if threads is not None:
        cmd.extend(["-j", str(threads)])
    if norm16:
        cmd.append("--normalize-16bit")
    return cmd


def run_rust_cli(
    items: list[InputItem],
    rust_bin: Path,
    *,
    preset: str = "default",
    config: Path | None = None,
    threads: int | None = None,
    warmup: int = 1,
    runs: int = 3,
    single_image_mode: bool = False,
) -> EngineRun:
    """Execute `cctag detect --json --all` on `items` cleanly across homogeneous groups."""
    groups: dict[tuple[int, int | None, bool], list[InputItem]] = defaultdict(list)
    for item in items:
        groups[(item.n_crowns, item.layers, item.normalize_16bit)].append(item)

    engine = EngineRun(name="cctag-rs (CLI)", mode="e2e_cli")
    peak_rss: int | None = None

    with tempfile.TemporaryDirectory(prefix="cctag_bench_rs_") as tmp_dir:
        tmp = Path(tmp_dir)
        group_cmds: list[tuple[list[InputItem], list[str], bool]] = []
        for g_idx, ((n_crowns, layers, norm16), g_items) in enumerate(sorted(groups.items())):
            use_single = single_image_mode and len(g_items) == 1
            target = g_items[0].path if use_single else tmp / f"group_{g_idx}.txt"
            if not use_single:
                target.write_text(
                    "\n".join(str(it.path) for it in g_items) + "\n", encoding="utf-8"
                )
            cmd = _build_rust_cli_cmd(
                rust_bin, target, use_single, n_crowns, layers, norm16, preset, config, threads
            )
            group_cmds.append((g_items, cmd, use_single))

        for _ in range(warmup):
            for _, cmd, _ in group_cmds:
                _run_with_rss(cmd, allow_rc_2=True)

        for _ in range(max(1, runs)):
            run_wall_ms = 0.0
            for g_items, cmd, use_single in group_cmds:
                stdout, _, group_wall_ms, rss = _run_with_rss(cmd, allow_rc_2=True)
                run_wall_ms += group_wall_ms
                if rss is not None:
                    peak_rss = rss if peak_rss is None else max(peak_rss, rss)

                parsed = json.loads(stdout)
                if use_single:
                    p_str = str(g_items[0].path)
                    engine.detections[p_str] = [parse_rust_marker_dict(m) for m in parsed]
                    engine.per_image_ms[p_str].append(group_wall_ms)
                else:
                    for entry in parsed:
                        p_str = str(Path(entry["path"]).resolve())
                        if entry.get("error"):
                            engine.errors[p_str] = str(entry["error"])
                            continue
                        engine.detections[p_str] = [
                            parse_rust_marker_dict(m) for m in (entry.get("markers") or [])
                        ]
                        if entry.get("elapsed_ms") is not None:
                            engine.per_image_ms[p_str].append(float(entry["elapsed_ms"]))
            engine.wall_runs_ms.append(run_wall_ms)

    engine.peak_rss_kb = peak_rss
    return engine


def _load_gray_u8(path: Path, *, normalize_16bit: bool) -> Any:
    import numpy as np
    from PIL import Image

    with Image.open(path) as im:
        raw = np.asarray(im)
        if normalize_16bit and raw.dtype == np.uint16:
            lo, hi = int(raw.min()), int(raw.max())
            if hi <= lo:
                return np.zeros_like(raw, dtype=np.uint8)
            return (
                ((raw.astype(np.float32) - lo) * (255.0 / (hi - lo))).clip(0, 255).astype(np.uint8)
            )
        if raw.dtype == np.uint16:
            return (raw >> 8).astype(np.uint8)
        if raw.ndim == 2:
            return np.ascontiguousarray(raw, dtype=np.uint8)
        return np.asarray(im.convert("L"), dtype=np.uint8)


def _build_py_params(
    cctag_mod: Any,
    n_crowns: int,
    layers: int | None,
    preset: str,
    config: Path | None,
    threads: int | None,
) -> Any:
    if config is not None:
        params = cctag_mod.Params.from_json(config.read_text(encoding="utf-8"))
        params.n_crowns = n_crowns
    else:
        factories = {
            "low-contrast": cctag_mod.Params.for_low_contrast,
            "large-markers": cctag_mod.Params.for_large_markers,
            "low-memory": cctag_mod.Params.low_memory,
            "localize-only": cctag_mod.Params.localize_only,
        }
        factory = factories.get(preset)
        params = factory(n_crowns) if factory is not None else cctag_mod.Params(n_crowns=n_crowns)

    if layers is not None:
        params.number_of_multires_layers = layers
        params.number_of_processed_multires_layers = layers
    params.num_threads = threads
    return params


def _records_from_py_result(res: Any) -> list[DetectedMarkerRecord]:
    records: list[DetectedMarkerRecord] = []
    for m in res:
        outer = m.outer_ellipse
        records.append(
            DetectedMarkerRecord(
                id=m.id,
                x=float(m.x),
                y=float(m.y),
                status=str(m.status),
                pyramid_level=int(m.pyramid_level),
                quality=float(m.quality),
                outer_a=float(outer.a) if outer is not None else None,
                outer_b=float(outer.b) if outer is not None else None,
                outer_angle=float(outer.angle) if outer is not None else None,
            )
        )
    return records


def run_rust_python_in_process(
    items: list[InputItem],
    *,
    preset: str = "default",
    config: Path | None = None,
    threads: int | None = None,
    warmup: int = 1,
    runs: int = 3,
) -> EngineRun:
    """Benchmark `cctag-core` in-process via `cctag.Detector.detect_batch` (0 disk I/O)."""
    import cctag

    grouped: dict[tuple[int, int | None], tuple[Any, list[InputItem], list[Any]]] = {}
    for item in items:
        arr_u8 = _load_gray_u8(item.path, normalize_16bit=item.normalize_16bit)
        key = (item.n_crowns, item.layers)
        if key not in grouped:
            params = _build_py_params(cctag, item.n_crowns, item.layers, preset, config, threads)
            grouped[key] = (cctag.Detector(params=params), [], [])
        grouped[key][1].append(item)
        grouped[key][2].append(arr_u8)

    groups = list(grouped.values())
    engine = EngineRun(name="cctag-rs (in-proc batch)", mode="in_process_batch")
    for _ in range(warmup):
        for detector, _, g_arrays in groups:
            detector.detect_batch(g_arrays, reliable_only=False)

    for run_idx in range(max(1, runs)):
        t0 = time.perf_counter()
        batch_outputs: list[tuple[list[InputItem], list[Any]]] = []
        for detector, g_items, g_arrays in groups:
            res_list = detector.detect_batch(g_arrays, reliable_only=False)
            if run_idx == 0:
                batch_outputs.append((g_items, res_list))
        engine.wall_runs_ms.append((time.perf_counter() - t0) * 1000.0)
        if run_idx == 0:
            for g_items, res_list in batch_outputs:
                for item, res in zip(g_items, res_list):
                    engine.detections[str(item.path)] = _records_from_py_result(res)

    for _ in range(max(1, runs)):
        for detector, g_items, g_arrays in groups:
            for item, arr_u8 in zip(g_items, g_arrays):
                t0 = time.perf_counter()
                detector.detect(arr_u8, reliable_only=False)
                engine.per_image_ms[str(item.path)].append((time.perf_counter() - t0) * 1000.0)

    return engine


def run_cpp_oracle(
    items: list[InputItem],
    cpp_bin: Path,
    *,
    cpp_args: str = "-n {n_crowns} -i {image}",
    warmup: int = 1,
    runs: int = 3,
) -> EngineRun:
    """Execute upstream `alicevision/CCTag` `./detection` (or custom oracle wrapper) on `items`."""
    if not cpp_bin.is_file():
        raise FileNotFoundError(f"C++ CCTag binary not found: {cpp_bin}")

    engine = EngineRun(name="alicevision/CCTag (C++)", mode="e2e_cli")
    peak_rss: int | None = None
    arg_tokens = shlex.split(cpp_args)

    def build_cmd(item: InputItem) -> list[str]:
        rendered = [
            tok.format(
                n_crowns=item.n_crowns,
                image=str(item.path),
                layers=item.layers if item.layers is not None else 4,
            )
            for tok in arg_tokens
        ]
        return [str(cpp_bin), *rendered]

    for _ in range(warmup):
        for item in items:
            _run_with_rss(build_cmd(item), allow_rc_2=False)

    for _ in range(max(1, runs)):
        run_wall_ms = 0.0
        for item in items:
            p_str = str(item.path)
            try:
                stdout, stderr, dt_ms, rss = _run_with_rss(build_cmd(item), allow_rc_2=False)
            except Exception as exc:  # pragma: no cover - surfaced to report
                engine.errors[p_str] = str(exc)
                continue
            run_wall_ms += dt_ms
            if rss is not None:
                peak_rss = rss if peak_rss is None else max(peak_rss, rss)
            engine.per_image_ms[p_str].append(dt_ms)
            # Upstream `./detection` writes detections to stderr under PRINT_TO_CERR.
            engine.detections[p_str] = parse_cpp_output(stdout if stdout.strip() else stderr)
        engine.wall_runs_ms.append(run_wall_ms)

    engine.peak_rss_kb = peak_rss
    return engine
