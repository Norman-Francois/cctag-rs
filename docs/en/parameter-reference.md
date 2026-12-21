> **Note**: English reference documentation (last synchronized: 2026-12-20).

# Parameter Reference (`Params`) and Tuning Profiles

All pipeline parameters are grouped in the [`Params`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/src/params.rs) struct (no mutable global state, serializable via `serde` with `#[serde(default)]`).

---

## 1. The 33 Fields of `Params` by Stage

### S1 — Multi-Resolution Pyramid & Target Geometry

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `n_crowns` | `usize` | `3` | `_nCrowns` | Number of rings (`3` or `4` only). Determines `n_circles() = 2 * n_crowns` (`6` or `8`) and the built-in bank (`32` or `128` IDs). |
| `number_of_multires_layers` | `usize` | `4` | `_numberOfMultiresLayers` | Total number of pyramid levels built (level `0` = original image, level `k` downsampled by `2^k`). |
| `number_of_processed_multires_layers` | `usize` | `4` | `_numberOfProcessedMultiresLayers` | Number of levels actually processed (`0..k`, coarse to fine). Increase to `5` or `6` to detect very large markers close to the camera. |

### S2 — Edge Detection (Canny 9×9 + Thinning)

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `canny_thr_low` | `f32` | `0.01` | `_cannyThrLow` | Normalized low Canny hysteresis threshold (multiplied by `256.0` in S2). Lower (e.g. `0.005`) for very low-contrast images; raise on noisy images. |
| `canny_thr_high` | `f32` | `0.04` | `_cannyThrHigh` | Normalized high Canny threshold (must satisfy `canny_thr_low < canny_thr_high`). |
| `max_edges` | `u32` | `20_000` | `MAX_POINTS` | Field kept for JSON/C++ API compatibility (no active effect). In pure Rust, `EdgePointCollection` is dynamic and does not truncate edge points (ADR-0021). |

### S3 — Field-Line Voting (`Bresenham` + Radial Jumps)

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `dist_search` | `usize` | `30` | `_distSearch` | Maximum distance (in pixels at the current level) of a field-descent jump along the gradient. |
| `thr_gradient_mag_in_vote` | `i32` | `2500` | `_thrGradientMagInVote` | Threshold on squared magnitude (`dx² + dy²`) controlling local gradient updates after the first step in `field_descent`. |
| `angle_voting` | `f32` | `0.0` | `_angleVoting` | Minimum threshold on `-g_a · g_b >= 0` if `0.0`, or `-g_a · g_b >= angle_voting * ||g_a|| * ||g_b||` otherwise, to validate a jump along a field line (ADR-0039). |
| `ratio_voting` | `f32` | `4.0` | `_ratioVoting` | Maximum allowed factor between two consecutive ring widths along a chain of `2N - 1` jumps. |
| `min_votes_to_select_candidate` | `usize` | `3` | `_minVotesToSelectCandidate` | Minimum number of votes received by an inner point to be selected as a *seed*. |
| `maximum_nb_seeds` | `usize` | `500` | `_maximumNbSeeds` | Minimum cap on *seeds* processed in loop 1 (the effective cap is `max(height / 2, maximum_nb_seeds)`). |
| `average_vote_min` | `f32` | `0.0` | `_averageVoteMin` | Field kept for C++ configuration compatibility (`Parameters`). |

### S4 — Convex Linking, LMeDs, `Pcg32`, and Ellipse Growing

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `window_size_on_inner_elliptic_segment` | `usize` | `20` | `_windowSizeOnInnerEllipticSegment` | Angular window size during local convex edge tracing (`edge_linking`). |
| `maximum_nb_candidates_loop_two` | `usize` | `40` | `_maximumNbCandidatesLoopTwo` | Maximum number of segments from loop 1 examined in loop 2 (robust fitting + ellipse growing). |
| `min_points_segment_candidate` | `usize` | `10` | `_minPointsSegmentCandidate` | Minimum number of voting points (*children*) required to attempt an LMeDs fit. |
| `thresh_robust_estimation_of_outer_ellipse` | `f32` | `30.0` | `_threshRobustEstimationOfOuterEllipse` | Multiplier on the LMeDs median to filter *inlier* points of the candidate outer ellipse. |
| `ellipse_growing_elliptic_hull_width` | `f32` | `2.3` | `_ellipseGrowingEllipticHullWidth` | Width (half-thickness in pixels) of the elliptic corridor during `ellipse_growing`. |
| `thr_median_distance_ellipse` | `f32` | `3.0` | `_thrMedianDistanceEllipse` | Maximum tolerated median polar distance between retained points and the Fitzgibbon-fitted ellipse. |
| `seed` | `u64` | `271_828` | `pcg32(271828)` | Seed for the local `Pcg32` PRNG used by LMeDs (guarantees strict determinism, ADR-0005 / ADR-0031). |

### S5 — Assembly and Multi-Ring Validation

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `search_for_another_segment` | `bool` | `true` | `_searchForAnotherSegment` | Enables `is_another_segment` to merge two complementary arcs when `0.25 < quality < 0.70`. |

### S7 — Radial Cuts, Center Optimization, and Orazio

| Field | Type | Default | C++ Equivalent | Role and Impact |
| :--- | :---: | :---: | :--- | :--- |
| `do_identification` | `bool` | `true` | `_doIdentification` | If `false`, returns geometric localization (`Unidentified`, outer ellipse and initial center, deduplicated across levels) without rectification or Orazio voting (ADR-0039). |
| `n_samples_outer_ellipse` | `usize` | `150` | `_nSamplesOuterEllipse` | Maximum number of angularly ordered outer points retained to generate initial cuts. |
| `num_cuts_in_ident_step` | `usize` | `22` | `_numCutsInIdentStep` | Maximum number of radial cuts selected uniformly (among those with `var / var_max > 0.5`). |
| `num_samples_outer_edge_points_refinement` | `usize` | `20` | `_numSamplesOuterEdgePointsRefinement` | Number of samples along the normal during sub-pixel refinement (`outer_edge_refinement`, `>= 2`). |
| `imaged_center_n_grid_sample` | `usize` | `5` | `_imagedCenterNGridSample` | Side length of the imaged-center search grid (must be **odd and `>= 5`**, e.g. `5`, `7`, `9`). |
| `imaged_center_neighbour_size` | `f32` | `0.20` | `_imagedCenterNeighbourSize` | Initial half-width of the center search window in the conditioned frame (finite and `> 0.0`). |
| `min_ident_proba` | `f32` | `1e-6` | `_minIdentProba` | Minimum Orazio probability to classify a marker as `DetectionStatus::Reliable` (otherwise `Unidentified`). |
| `sample_cut_length` | `usize` | `100` | `_sampleCutLength` | Number of samples per rectified radial cut (`>= 2`, default `100`, ADR-0039). |
| `cuts_selection_trials` | `usize` | `500` | `_cutsSelectionTrials` | Field kept for JSON/C++ API compatibility with no active effect (`select_cuts` uses uniform deterministic selection). |
| `use_lm_dif` | `bool` | `true` | `_useLMDIF` | Field kept for JSON/C++ API compatibility with no active effect (optimization uses the multi-scale grid matching C++, ADR-0022). |

### CPU Execution & Memory Control (Rust Extensions)

| Field | Type | Default | Role and Impact |
| :--- | :---: | :---: | :--- |
| `num_threads` | `Option<usize>` | `None` | `None` = auto (global Rayon pool, all cores); `Some(1)` = strictly sequential execution; `Some(n)` = dedicated pool of `n` threads. |
| `max_concurrent_images` | `usize` | `2` | In batch mode (`detect_batch` / CLI directory), bounds the number of in-flight images simultaneously (`>= 1`) to limit peak RAM on 24+ MP images. |

---

## 2. Validation Rules (`Params::validate()`)

The following invariants are checked before any detection (returns `CctagError::Config` on failure, ADR-0039):

1. `num_threads != Some(0)` (use `None` for auto).
2. `max_concurrent_images >= 1`.
3. `n_crowns == 3 || n_crowns == 4`.
4. `number_of_multires_layers >= 1`, `number_of_processed_multires_layers >= 1`, and `number_of_processed_multires_layers <= number_of_multires_layers`.
5. `imaged_center_n_grid_sample >= 5` and odd (`% 2 == 1`).
6. `canny_thr_low` and `canny_thr_high` finite, `canny_thr_low >= 0.0`, and `canny_thr_low < canny_thr_high`.
7. `sample_cut_length >= 2`.
8. `num_samples_outer_edge_points_refinement >= 2`.
9. `imaged_center_neighbour_size` finite and `> 0.0`.

---

## 3. Named Heuristic Constants (Inherited from `alicevision/CCTag`)

Grouped on `Params` in accordance with [ADR-0008](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0008-heuristiques-isolees.md):

| Constant | Value | Meaning |
| :--- | :---: | :--- |
| `Params::ABSOLUTE_MIN_REAL_SIZE` | `50.0` | Absolute minimum perimeter in full-resolution pixels (`quality * real_perim`) below which a candidate is rejected. |
| `Params::REAL_SIZE_REJECTION` | 5 steps `(qmax, lo, hi)` | Progressive rejection by coverage quality (`<= 0.35` if `>= 300`, `<= 0.45` if `[200, 300[`, `<= 0.50` if `[70, 200[`, `<= 0.96` if `[50, 70[`). |
| `Params::AXIS_RATIO_LOOSE_MIN / MAX` | `0.05` / `20.0` | Bounds on the `a / b` ratio in stage S4 (candidate creation). |
| `Params::AXIS_RATIO_STRICT_MIN / MAX` | `0.125` / `8.0` | Bounds on the `a / b` ratio in final S5 validation (max perspective ~82°). |
| `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR` | `2.5` | Search radius `flow_length * 2.5` for assembling a second segment. |
| `Params::ASSEMBLY_FLOW_LENGTH_MIN / MAX_RATIO` | `0.666` / `1.5` | Field-length tolerance between two complementary segments. |
| `Params::ASSEMBLY_QUALITY_MIN / MAX` | `0.25` / `0.70` | Quality range triggering the search for a complementary segment. |
| `Params::RETRO_HULL_WIDTH` | `3.6` | Elliptic corridor width during final S5 validation. |
| `Params::OUTLIER_MAX_ITERATIONS` | `60` | Maximum subsample size (`max_size`) passed to LMeDs. |
| `Params::RETRO_OUTLIER_THRESHOLD` | `20.0` | LMeDs multiplier during S6 reprojection at level 0. |

---

## 4. Ready-to-Use Profiles

### Profile 1 — Photogrammetry Default (24 MP, 16 GB RAM)
- `Params::default()`: `n_crowns = 3`, `layers = 4`, `num_threads = None`, `max_concurrent_images = 2`.
- Ballpark at 24 MP: `~1.45 s/image`, peak RAM `~2.45 GiB` with `max_concurrent_images = 2`.

### Profile 2 — Large Markers Close to the Camera (`> 250 px` radius)
```json
{
  "n_crowns": 3,
  "number_of_multires_layers": 5,
  "number_of_processed_multires_layers": 5
}
```

### Profile 3 — Low-Contrast or Underexposed Images
```json
{
  "canny_thr_low": 0.005,
  "canny_thr_high": 0.02,
  "thr_gradient_mag_in_vote": 1200
}
```
*(Note: lowering Canny thresholds increases the number of edge points and therefore S3 voting time.)*

### Profile 4 — Memory-Constrained Machine (8 GB RAM, 24–48 MP photos)
```json
{
  "num_threads": 4,
  "max_concurrent_images": 1
}
```

### Profile 5 — Pure Geometric Localization Without Identification
```json
{
  "do_identification": false
}
```
Returns all geometric candidates as `DetectionStatus::Unidentified` with their outer ellipse and initial center.
