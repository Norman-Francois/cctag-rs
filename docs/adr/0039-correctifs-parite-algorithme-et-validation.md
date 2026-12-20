# ADR-0039 — S2–S7 algorithmic parity fixes and validation hardening

- **Status**: Accepted
- **Date**: 2026-12-19

## Context

A full audit of the S2–S7 pipeline, `Params` configuration, API documentation,
and `overlay` rendering identified several residual discrepancies relative to
`alicevision/CCTag` as well as numerical and geometric edge cases:

- **S2 (`canny.rs`)**: *thinning* did not zero out the `1 px` border of
  `edges`, leaving unthinned border edges inconsistent with the `temp` buffer.
- **S3 (`vote.rs`)**: `field_descent` did not re-read the gradient at the new
  pixel `(x, y)` after the first `update_xy` and did not check bounds or a
  possible zero dot product; `angle_ok` did not multiply a non-zero `threshold`
  by `pa.magnitude * pb.magnitude`.
- **S4 (`flow.rs`, `fitting.rs`)**: `link_direction` computed `average_vote`
  over `segment.len()` after insertion instead of the branch length before
  incrementing, and truncated the wrong end when `dir < 0` (`push_front`);
  `received * received` could overflow `i32`; `svd_2x2_sym` /
  `fit_ellipse_points` masked negative eigenvalues via `.abs()` instead of
  rejecting imaginary ellipses; LMeDs rejected perfect ellipses when
  `best_median == 0.0`.
- **S5–S6 (`assemble.rs`, `reproject.rs`, `pipeline.rs`)**: `assemble` was an
  undeprecated no-op; `select_edge_points_in_hull` visited the center row
  `y = y_center` twice; `prepare_marker` did not rescale `center_img` and
  `fallback_outer_points` to level 0 when `refine_outer_ellipse` failed at
  `pyramid_level > 0`; `update_markers` did not deduplicate overlapping
  `Unidentified` markers in localization-only mode (`!do_identification`).
- **S7 (`identify/*`)**: `rectify_signal` did not reset `cut.out_of_bounds`,
  so an out-of-frame grid candidate could permanently invalidate a cut;
  `orazio::vote` voted for ID `0` when `max_logp` was non-finite;
  `SIGNAL_LENGTH = 100` was hardcoded instead of honoring
  `params.sample_cut_length`.
- **Validation & API (`params.rs`, `lib.rs`, `overlay.rs`)**:
  `Params::validate` accepted degenerate bounds (`0` pyramid layers, grid
  `< 5`, `canny_thr_low < 0` or non-finite, `sample_cut_length < 2`, etc.);
  `DetectedMarker::quality` documentation was imprecise;
  `overlay::draw_markers` panicked on very small images (`max_x < 2` or
  `max_y < 2`).

## Decision

Fix all of these issues using a strict TDD workflow (one dedicated regression
test per bug):

1. **S2 (`image/canny.rs`)**: in `thin`, zero out the `1 px` border (rows `0`
   and `h - 1`, columns `0` and `w - 1`) after pass 2.
2. **S3 (`detect/vote.rs`)**:
   - In `field_descent`, after the first `update_xy`, check
     `0 <= x < w && 0 <= y < h` (return `None` if out of bounds), read
     `(dx2, dy2)` at the new pixel `cur = y * width + x`, test
     `dx2² + dy2² > threshold_squared`, and only update `(dx, dy)` when
     `flip != 0` and the major component is non-zero (avoids `0/0` → `NaN` and
     `/0` → `Inf`).
   - In `angle_ok`, keep `-(pa.gx * pb.gx + pa.gy * pb.gy) >= 0.0` when
     `threshold == 0.0`, and compare against
     `threshold * pa.magnitude * pb.magnitude` otherwise.
3. **S4 (`detect/flow.rs`, `detect/fitting.rs`)**:
   - In `link_direction`, track `branch_len` (initialized to `1` for the *seed*)
     to compute `average_vote` before incrementing; for
     `iterations == MAX_LENGTH || stop == -2`, mark `take(len - window)` when
     `dir > 0` and `skip(window)` when `dir < 0`.
   - In `build_candidates_with_rng`, accumulate `received: usize` and compute
     `(received as f32) * (received as f32) / voted as f32`.
   - In `svd_2x2_sym` / `fit_ellipse_points`, remove `.abs()` on eigenvalues
     and reject any non-finite or `<= 0.0` eigenvalue with
     `Err(CctagError::EllipseFitting(...))`.
   - In `robust_outlier_removal_with_rng`, use
     `distance <= threshold * best_median.max(f32::EPSILON)`.
4. **S5–S6 (`detect/assemble.rs`, `detect/reproject.rs`, `detect/pipeline.rs`)**:
   - Mark `assemble` with
     `#[deprecated(note = "no-op kept for compatibility; use finalize_level_markers_with_rng")]`.
   - In `select_edge_points_in_hull`, start the downward loop at `y_center - 1`
     when `y_center < h` (or `h - 1` when `y_center >= h`).
   - In `prepare_marker`, if `pyramid_level > 0` and `refine_outer_ellipse`
     returns `None`, multiply `center_img` and each `OuterPoint::pos` in
     `fallback_outer_points` by `level_marker.scale`.
   - In `update_markers`, also deduplicate overlapping `Unidentified` markers
     when `!params.do_identification`, while keeping `Reliable`-only
     deduplication when `params.do_identification == true`.
5. **S7 (`identify/cut.rs`, `identify/optimize.rs`, `identify/orazio.rs`)**:
   - Reset `cut.out_of_bounds = false` at the beginning of `rectify_signal`.
   - Skip the cut (`continue`) in `orazio::vote` when `!max_logp.is_finite()`.
   - Replace the hardcoded `SIGNAL_LENGTH = 100` constant with
     `params.sample_cut_length` (default kept at `100`) in `collect_cuts`,
     `rectify_signal`, `rectify_all`, `cost_function`, `optimize_one_step`, and
     `refine_conic_family`.
6. **Configuration, API, and overlay (`params.rs`, `lib.rs`, `overlay.rs`)**:
   - Harden `Params::validate`: reject `number_of_multires_layers == 0`,
     `number_of_processed_multires_layers == 0`,
     `imaged_center_n_grid_sample < 5` (always odd), `canny_thr_low < 0.0` or
     non-finite, `canny_thr_high` non-finite, `sample_cut_length < 2`,
     `num_samples_outer_edge_points_refinement < 2`, and
     `imaged_center_neighbour_size <= 0.0` or non-finite.
   - Explicitly document `use_lm_dif`, `cuts_selection_trials`, and `max_edges`
     as fields kept for JSON/API compatibility with no active effect.
   - Fix the documentation of `DetectedMarker::quality` (`1.0 / residual` when
     identified, `scale * sum(normGradient)` when `!do_identification`).
   - In `overlay.rs`, bound `min_x = 2.min(max_x)` and `min_y = 2.min(max_y)`
     before `.clamp(...)`.

## Consequences

- **Positive**:
  - Improved parity against the C++ oracle on official fixtures
    (`golden_images.rs`, `11/11` reliable markers, sequential/parallel
    bit-for-bit parity preserved):
    - `01.png` (`5/5`): mean center error reduced from **`0.3075 px` →
      `0.2074 px` (`-33%`)** (`id 0`: `0.1776 → 0.0998 px`, `id 15`:
      `0.2126 → 0.0917 px`, `id 16`: `0.5444 → 0.1676 px`, `id 19`:
      `0.3831 → 0.2865 px`, `id 20`: `0.2197 → 0.3914 px`).
    - `02.png` (`6/6`): mean center error reduced from **`0.2597 px` →
      `0.2436 px`** (`id 16`: `0.2315 → 0.1044 px`).
  - Eliminated risks of `NaN`, `i32` overflow, imaginary ellipses, spurious ID
    `0` votes, poisoned out-of-bounds cuts, and `overlay` panics on small
    images.
  - `params.sample_cut_length` is now actually respected and `Params::validate`
    blocks degenerate configurations up front.
- **Negative / Caveats**:
  - `Params::validate` now rejects certain edge-case configurations (e.g.,
    `imaged_center_n_grid_sample = 3`, `number_of_multires_layers = 0`,
    `sample_cut_length < 2`).
  - On the multi-level synthetic target `id = 5` (`layers = 2`), after the
    combined fix to `field_descent` and S6 non-duplication, level `L=1`
    (`quality = 2.0975`, error `0.1888 px`) edges out level `L=0`
    (`quality = 2.0943`, error `0.1308 px`) by `0.15%`, while remaining under
    `0.20 px`.
