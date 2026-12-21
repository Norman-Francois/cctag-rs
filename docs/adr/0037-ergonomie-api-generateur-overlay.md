# ADR-0037 — API ergonomics (helpers, presets, raw inputs), SVG/PNG generator, CSV, and `overlay` feature

- **Status**: Accepted
- **Date**: 2026-12-18

> **Update (2026-12-20)** — the default feature set of `cctag-core` is now `default = ["parallel", "serde", "image-io", "pdf"]` (not `["parallel"]`). `overlay` remains disabled by default and enabled by the CLI.

## Context

The initial API of `cctag-core` (`detect(&GrayImage, &Params)`) and
`cctag-cli` required callers to manually handle:
- internal details of `DetectedMarker` (`ellipses.last()`, homogeneous `3×3`
  multiplication with `homography`);
- the 33 fields of `Params` with no domain profiles or *builder* methods;
- already-decoded `image::GrayImage` values (no direct access from a file,
  `DynamicImage`, or raw camera buffer `&[u8]` with *stride* / RGB);
- an external script to generate printable targets or convert results to CSV;
- a color overlay renderer implemented only inside `cctag-cli` (via
  `imageproc`).

## Decision

1. **Dependency-free helpers (Pack 1)**:
   - `Ellipse`: `area()`, `eccentricity()`, `sample_points(n)`, `bounding_box()`.
   - `DetectedMarker`: `is_reliable()`, `outer_ellipse()`, `inner_ellipse()`,
     `image_to_plane()`, `plane_to_image()`, `quad_corners()`, `bounding_box()`.
   - `MarkerBank::identify_zero_based()` in addition to `identify()` (1-based
     kept for C++ compatibility).
2. **Presets & fluent *builders* on `Params` (Pack 2)**:
   `new`, `three_crowns`, `four_crowns`, `for_large_markers`,
   `for_low_contrast`, `low_memory`, `localize_only` and `with_threads`,
   `with_max_concurrent_images`, `with_layers`, `with_seed`,
   `with_identification`.
3. **Flexible image inputs (Pack 3)**:
   `detect_file`, `detect_image`, `detect_raw_gray` (supports camera/FFI
   `stride`), `detect_raw_rgb`.
4. **Target generator (Pack 4, `generator.rs`)**:
   `render_marker_gray` (`8×8` supersampled) and `render_marker_svg` (vector in
   millimeters, 0 dependencies).
5. **Optional `overlay` feature and CLI improvements (Pack 5)**:
   - `overlay = []` in `crates/cctag-core/Cargo.toml` (disabled by default, 0
     external dependencies: pure Rust Bresenham + centered cross + `5×7` bitmap
     font on `image::RgbImage`).
   - `cctag-cli` enables `features = ["overlay"]` (removing the `imageproc`
     dependency from the CLI), adds `--csv`, and adds the `cctag generate`
     subcommand.

## Consequences

- **Positive**: ergonomic API comparable to AprilTag/ArUco while keeping
  `cctag-core` minimal by default (`default = ["parallel"]`), ready for future
  Python/C bindings, and a standalone CLI binary for generating SVG/PNG targets
  and exporting CSV/color overlays.
- **Negative**: slight expansion of the `cctag-core` public surface (100%
  backward compatible with all existing code).
