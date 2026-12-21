# ADR-0038 — Python bindings `cctag` via PyO3, `rust-numpy`, and Maturin (`abi3`)

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

Users in photogrammetry, robotics, and computer vision mostly work in Python
with **NumPy** and **OpenCV** (where color images are loaded in **BGR** by
default) or **Pillow**. They expect:
- a one-line API (`cctag.detect(source)`), accepting a file path, `np.ndarray`,
  or `PIL.Image` interchangeably;
- native zero-copy-color support for BGR (as well as RGBA/BGRA) and
  non-contiguous slices;
- GIL release (`py.allow_threads`) during Rust computation and parallel batch
  processing;
- full strict typing (`py.typed` + `.pyi` stubs checked by `mypy --strict`)
  with no heavy mandatory dependencies (only `numpy` is required);
- no `libpython` requirement to compile the pure Rust workspace (`cctag-core` +
  `cctag-cli`).

## Decision

1. **Native BGR/RGBA/BGRA support in `cctag-core`**:
   - `color_buffer_to_gray` and `detect_raw_bgr`, `detect_raw_rgba`,
     `detect_raw_bgra` convert directly to `GrayImage` using fixed BT.601
     luminance (identical to OpenCV `cvtColor`), without allocating an
     intermediate color copy (~72 MB saved on 24 MP).
   - `OverlayStyle::to_bgr()` and `draw_markers_raw(..., bgr)` draw in place on
     RGB or BGR buffers.
2. **`crates/cctag-py` crate isolated from the Cargo workspace**:
   - Excluded from `[workspace]` via `exclude = ["crates/cctag-py"]` so that
     `cargo test --workspace` stays self-contained without Python.
   - Compiled into the native module `_cctag` with `pyo3 = "0.24"` (`abi3-py39`),
     `numpy = "0.24"`, and `maturin` (PyPI package `cctag-rs`, importable
     module `cctag`).
3. **Two-tier API and typed Python wrapper**:
   - Rust core `_cctag` exposing `Params` (33 fields + presets), `MarkerBank`,
     `Detector`, `Marker`, `Ellipse`, `Status`, `OverlayStyle`,
     `draw_overlay_array`, `draw_overlay_file`, `generate`, `generate_svg`, and
     the exception hierarchy (`CctagError` → `InvalidParamsError`,
     `InvalidImageError`, `BankError`).
   - Python wrapper `cctag` (`__init__.py`, `result.py`, `_input.py`,
     `_cctag.pyi`, `py.typed`) providing file / NumPy / PIL polymorphism,
     `color_order="rgb" | "bgr"`, `DetectionResult` (implements
     `Sequence[Marker]`, `.reliable`, `.centers()`, `.to_csv()`, `.to_json()`,
     `.to_pandas()`, `.to_polars()`, `_repr_html_()`), validated with
     `mypy --strict` and `ruff`.

## Consequences

- **Positive**: simple installation via `abi3` wheels (Python ≥ 3.9) with no
  OpenCV or C++ compiler; zero copy on C-contiguous NumPy arrays; exact parity
  with `cctag-core`; no regressions or build constraints on `cctag-core` /
  `cctag-cli`.
- **Negative**: updating a field of `Params` in `cctag-core` must be mirrored
  in `crates/cctag-py/src/params.rs` and `_cctag.pyi` (covered by
  `test_params_all_fields_copy_and_dict`).
