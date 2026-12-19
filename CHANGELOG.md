# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- `LICENSE` (MPL-2.0), `NOTICE` (upstream `alicevision/CCTag` attribution for ratio tables, 9x9 Canny kernels, and golden fixtures), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `.github/dependabot.yml`, and GitHub templates.
- GitHub Actions workflows for CI (Rust + Python), PyPI wheel publishing (`maturin`), and CLI release binaries.
- `cctag-cli`: `--version` flag, `--config <params.json>`, `--preset <default|low-contrast>`, `-o / --output <file>`, unique overlay filenames in `--recursive` batch mode, non-zero exit code on batch failures, and CLI unit/integration tests.
- Enabled `tiff` and `bmp` image decoding features in `image` dependency to match advertised formats.

### Changed
- `CODE_OF_CONDUCT.md`: directed abuse and harassment reports to a private channel (GitHub Security Advisories / private maintainer contact) instead of public GitHub Issues.
- `crates/cctag-py`: lowered `rust-version` to `1.80`, replaced placeholder repository URLs with `Norman-Francois/cctag-rs`, and converted README links to absolute GitHub URLs for PyPI rendering.
- `cctag-py`: `detect_batch_files` now decodes and processes images in bounded chunks (`max_concurrent_images`) instead of loading all images into memory upfront.
- `cctag-py`: `DetectionResult.to_csv()` now includes outer ellipse geometry (`a_outer`, `b_outer`, `angle_rad`) alongside existing columns.
- English READMEs, CLI help messages, and complete package metadata for `crates.io`, `docs.rs`, and `PyPI`.

## [0.1.0] - 2026-12-18

### Added
- Pure-Rust, deterministic, parallelized port of `alicevision/CCTag` (`cctag-core`) supporting 3-crown and 4-crown markers (S1–S7 pipeline).
- Command-line interface (`cctag-cli`) with single-image and bounded-RAM batch processing, JSON/CSV export, color overlay rendering, and SVG/PNG marker generation.
- Python bindings (`cctag-rs` via PyO3 + `rust-numpy`, `abi3-py39`, PEP 561 type stubs) with GIL-free batch detection, OpenCV `BGR` support, Pandas/Polars export, overlay rendering, and marker generation.

[Unreleased]: https://github.com/Norman-Francois/cctag-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Norman-Francois/cctag-rs/releases/tag/v0.1.0
