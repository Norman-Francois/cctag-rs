# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-24

### Added
- `cctag-core`: unofficial, independent pure-Rust, deterministic, parallelized port of `alicevision/CCTag` supporting 3-crown (`0..=31`) and 4-crown (`0..=127`) markers (full S1–S7 pipeline), bounded-RAM batch processing, SVG/PNG target generation, color overlay rendering, vector PDF 1.4 printable marker sheet generation (`pdf-writer` with crop marks and a 50 mm verification ruler), optional features (`parallel`, `serde`, `image-io`, `pdf`, `overlay`, `internals`), TIFF/BMP/PNG/JPEG decoding, separable 9x9 DoG gradient filter (ADR-0040), batched 25-point S7 lock-step grid search (ADR-0041), and thin LTO + single codegen unit release profiles (ADR-0042).
- `cctag-cli`: `cctag` binary with `detect`, `generate`, `init-config`, and `completions` (`bash`, `zsh`, `fish`, `powershell` via `clap_complete`); `--from-file` (including `-` for stdin), `--format <text|json|csv|metashape|meshroom|colmap>`, `--normalize-16bit`, `--debug-dir`, `--quiet`, `--version`, `--config <params.json>`, `--preset`, `-o / --output <file>`, PDF sheet generation (`--format pdf --paper`), unique overlay filenames in `--recursive` batch mode, exit code `2` on partial batch failures, `cargo-binstall` metadata, and CLI unit/integration tests.
- `cctag-py` (`cctag-rs` on PyPI, `import cctag`): PyO3 0.30 + `rust-numpy` 0.30 (`abi3-py39`, Python 3.9+, NumPy 1.22+/2.x, PEP 561 type stubs) with GIL-free single, batch (chunked by `max_concurrent_images`), and lazy streaming (`iter_detect_batch`) detection; file path, `bytes`/`bytearray`/`io.BytesIO`, NumPy, OpenCV `BGR`, and Pillow inputs; `on_error="raise|skip"`; `FileNotFoundError`/`OSError` for unreadable paths; Pandas/Polars/JSON/CSV exports (including outer ellipse geometry `a_outer`, `b_outer`, `angle_rad`); overlay rendering; PNG/SVG/PDF generation; `Params.to_json()`/`from_json()`; `copy`/`deepcopy`/`pickle` support; and value equality on `Params`/`Marker`/`Ellipse`/`DetectionResult`.
- `cctag-c`: standalone C ABI crate (`cdylib`, `staticlib`, `rlib`) with `include/cctag.h` (verified via `cbindgen` in CI), reusable opaque `CctagDetector`, `CctagParams`, `CCTAG_PRESET_*` presets, and strided grayscale/RGB/BGR entry points.
- `cctag-wasm` & `web/`: standalone WebAssembly bindings (`wasm-bindgen`, no `rayon`) and interactive browser demo (with synthetic 3D perspective and stress-test controls) deployed to GitHub Pages.
- `fuzz/`: standalone `cargo-fuzz` harness (`detect_raw`, `params_json`).
- Documentation & project setup: Diátaxis MkDocs Material portal (`docs/en/`, `mkdocs.yml`, GitHub Pages workflow) with auto-generated Python API reference (`mkdocstrings`), 42 ADRs (`docs/adr/`), `examples/quickstart.ipynb`, `LICENSE` (MPL-2.0), `NOTICE` (upstream `alicevision/CCTag` attribution for ratio tables, 9x9 Canny kernels, and golden fixtures), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `CITATION.cff`, `.github/dependabot.yml`, and GitHub issue/PR templates.
- GitHub Actions CI/CD workflows for Rust/Python/C/C++17/`cbindgen`/`wasm-pack`/`cargo-deny`/MkDocs checks, crates.io publishing (with sparse-index propagation polling), PyPI wheel + `sdist` publishing via Trusted Publishing (with `twine check --strict` and wheel/`sdist` smoke tests), and multi-target CLI binary releases with `SHA256SUMS.txt`.

[Unreleased]: https://github.com/Norman-Francois/cctag-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Norman-Francois/cctag-rs/releases/tag/v0.1.0
