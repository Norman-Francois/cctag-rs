# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `cctag-c`: standalone C ABI crate (`cdylib`, `staticlib`, `rlib`) with `include/cctag.h` (verified via `cbindgen` in CI), reusable opaque `CctagDetector`, `CctagParams`, `CCTAG_PRESET_*` presets, and strided grayscale/RGB/BGR entry points.
- `cctag-wasm` & `web/`: standalone WebAssembly bindings (`wasm-bindgen`, no `rayon`) and interactive browser demo deployed to GitHub Pages.
- `cctag-core`: default `pdf` feature (`pdf-writer`) generating multi-page vector PDF 1.4 marker sheets with crop marks and a 50 mm verification ruler (`render_marker_sheet_pdf`, `PaperSize`, `PdfSheetOptions`).
- `cctag-cli`: subcommands `detect`, `init-config`, and `completions` (`bash`, `zsh`, `fish`, `powershell` via `clap_complete`); `--from-file`, `--format <text|json|csv|metashape|meshroom|colmap>`, `--normalize-16bit`, `--debug-dir`, `--quiet`, `--version`, `--config <params.json>`, `--preset`, `-o / --output <file>`, PDF sheet generation (`--format pdf --paper`), unique overlay filenames in `--recursive` batch mode, exit code `2` on partial batch failures, and CLI unit/integration tests.
- `cctag-py`: `bytes`/`bytearray`/`io.BytesIO` inputs, `iter_detect_batch` lazy bounded-RAM streaming, `on_error="raise|skip"`, `generate_pdf_sheet`, `Params.to_json()`/`from_json()`, `copy`/`deepcopy`/`pickle` support, and value equality on `Params`/`Marker`/`Ellipse`/`DetectionResult`.
- `fuzz/`: standalone `cargo-fuzz` harness (`detect_raw`, `params_json`).
- MkDocs Material documentation site (`docs/en/`, `mkdocs.yml`, GitHub Pages workflow) and interactive `examples/quickstart.ipynb` notebook.
- `LICENSE` (MPL-2.0), `NOTICE` (upstream `alicevision/CCTag` attribution for ratio tables, 9x9 Canny kernels, and golden fixtures), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `.github/dependabot.yml`, and GitHub templates.
- GitHub Actions workflows for CI (Rust + Python + C/C++17 + `cbindgen` + docs), PyPI wheel publishing (`maturin`), and CLI release binaries.
- Enabled `tiff` and `bmp` image decoding features in `image` dependency to match advertised formats.

### Changed
- Consolidated duplicate guides in `docs/en/` into a single canonical set of pages, fixed broken examples/claims, and updated README, `pyproject.toml`, and `guides.rs` cross-references.
- `CODE_OF_CONDUCT.md`: directed abuse and harassment reports to a private channel (GitHub Security Advisories / private maintainer contact) instead of public GitHub Issues.
- `crates/cctag-py`: lowered `rust-version` to `1.85`, replaced placeholder repository URLs with `Norman-Francois/cctag-rs`, converted README links to absolute GitHub URLs for PyPI rendering, and raised `FileNotFoundError`/`OSError` for missing or unreadable image files.
- `cctag-py`: `detect_batch_files` now decodes and processes images in bounded chunks (`max_concurrent_images`) instead of loading all images into memory upfront.
- `cctag-py`: `DetectionResult.to_csv()` now includes outer ellipse geometry (`a_outer`, `b_outer`, `angle_rad`) alongside existing columns.
- English READMEs, CLI help messages, ADRs, and complete package metadata for `crates.io`, `docs.rs`, and `PyPI`.

### Fixed
- `cctag-core`: scaled the `orazio::statistics` tail window proportionally (`30%..100%`) so custom `sample_cut_length` values (including `<= 30`) work while remaining bit-for-bit identical at `100`.
- `cctag-core`: removed the `+0.5 * scale` search offset from the fallback outer ellipse when S6 reprojection fails at `pyramid_level > 0`, keeping `ellipse`, `initial_center`, and `outer_points` aligned.
- `cctag-core`: evaluated the initial residual in `refine_conic_family` when `iterations == 0` (`neighbour_size * max_axis <= 0.02`) instead of rejecting with `f32::MAX`.

## [0.1.0] - 2026-12-18

### Added
- Pure-Rust, deterministic, parallelized port of `alicevision/CCTag` (`cctag-core`) supporting 3-crown and 4-crown markers (S1–S7 pipeline).
- Command-line interface (`cctag-cli`) with single-image and bounded-RAM batch processing, JSON/CSV export, color overlay rendering, and SVG/PNG marker generation.
- Python bindings (`cctag-rs` via PyO3 + `rust-numpy`, `abi3-py39`, PEP 561 type stubs) with GIL-free batch detection, OpenCV `BGR` support, Pandas/Polars export, overlay rendering, and marker generation.

[Unreleased]: https://github.com/Norman-Francois/cctag-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Norman-Francois/cctag-rs/releases/tag/v0.1.0
