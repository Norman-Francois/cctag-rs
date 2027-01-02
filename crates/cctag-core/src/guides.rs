//! Index of external guides hosted on the `cctag-rs` documentation portal.
//!
//! Narrative guides, tutorials, CLI documentation, Python API reference,
//! parameters, glossary, compatibility matrices, and algorithm deep dives are
//! maintained in a single canonical location under `docs/en/` and published at
//! **<https://norman-francois.github.io/cctag-rs/>** to prevent drift between
//! `cargo doc` and MkDocs.
//!
//! `docs.rs` / `cargo doc` serves as the canonical **Rust API reference** for
//! `cctag-core`.
//!
//! ## Quick links
//!
//! | Guide | URL |
//! | :--- | :--- |
//! | **Documentation Home** | <https://norman-francois.github.io/cctag-rs/> |
//! | **Getting Started & Installation** | <https://norman-francois.github.io/cctag-rs/tutorials/getting-started/> |
//! | **Rust Quickstart Tutorial** | <https://norman-francois.github.io/cctag-rs/tutorials/rust-quickstart/> |
//! | **Rust Guide (`Detector`, features, Rayon, JSON)** | <https://norman-francois.github.io/cctag-rs/guides/rust/> |
//! | **CLI Guide (`cctag`)** | <https://norman-francois.github.io/cctag-rs/guides/cli/> |
//! | **Benchmarking (`cctag-rs` vs C++)** | <https://norman-francois.github.io/cctag-rs/guides/benchmarking/> |
//! | **Python Guide** | <https://norman-francois.github.io/cctag-rs/guides/python/> |
//! | **Python API Reference** | <https://norman-francois.github.io/cctag-rs/reference/python-api/> |
//! | **Parameters Reference (all 33 `Params` fields)** | <https://norman-francois.github.io/cctag-rs/reference/parameters/> |
//! | **Compatibility & Stability Policy** | <https://norman-francois.github.io/cctag-rs/reference/compatibility/> |
//! | **Glossary** | <https://norman-francois.github.io/cctag-rs/reference/glossary/> |
//! | **Architecture & Determinism** | <https://norman-francois.github.io/cctag-rs/explanation/architecture/> |
//! | **Algorithm Internals (S1–S7)** | <https://norman-francois.github.io/cctag-rs/explanation/algorithm-internals/> |
//! | **Oracle Validation** | <https://norman-francois.github.io/cctag-rs/explanation/oracle-validation/> |
//! | **Architecture Decision Records (0001–0042)** | <https://norman-francois.github.io/cctag-rs/explanation/design-decisions/> |
//! | **Live WebAssembly Demo** | <https://norman-francois.github.io/cctag-rs/demo/> |
//!
//! ## Key Rust entry points
//!
//! - [`Detector`](crate::Detector) — reusable detector holding validated [`Params`](crate::Params) and [`MarkerBank`](crate::MarkerBank).
//! - [`detect`](crate::detect), `detect_file` *(feature `image-io`)*, [`detect_batch`](crate::detect_batch), [`detect_raw_gray`](crate::detect_raw_gray), [`detect_raw_bgr`](crate::detect_raw_bgr) — one-shot free functions.
//! - [`DetectedMarker`](crate::DetectedMarker) & [`Ellipse`](crate::Ellipse) — sub-pixel geometry, conic matrices, and homography helpers.
//! - [`render_marker_gray`](crate::render_marker_gray), [`render_marker_svg`](crate::render_marker_svg), `render_marker_sheet_pdf` *(feature `pdf`)* — printable target generators.
