# Algorithm Internals (S1–S7)

This page documents the stage-by-stage mathematical implementation of the **S1–S7** detection and identification pipeline inside `cctag-core`, plus exact geometric conventions compared to `alicevision/CCTag`.

For a higher-level overview of the workspace, determinism guarantees, and 24 MP RAM sizing, see **[Architecture & Design](architecture.md)**.

---

## 1. Per-Stage Mathematical Details

### S1 — Bilinear Pyramid (`crates/cctag-core/src/image/pyramid.rs`)

- Builds `L` levels (`levels[0]` = copy of the source image, `scale = 2^level`).
- Factor-of-2 downsampling matching `cv::resize(..., cv::INTER_LINEAR)` (including for odd dimensions):

```text
s_x = W_src / W_dst,    f_x(x) = (x + 0.5) * s_x - 0.5
```

- Precomputes the `fx` table across columns and parallelizes over rows (`par_chunks_mut`), using `f64` bilinear weights + `round_ties_even()`. Geometry matches `cv::resize(..., cv::INTER_LINEAR)` exactly; on `L > 0` levels, `f64` rounding differs from OpenCV's fixed-point `uint8` arithmetic by `±1 LSB` on a small fraction of pixels.

### S2 — Canny `9×9`, L2 Magnitude, and Thinning (`image/canny.rs`, `edges.rs`)

1. **`9×9` separable DoG filtering**: uses the rank-1 factorization of `KERNEL_DX` (kept under `#[cfg(test)]` only) into 1D kernels `KERNEL_G_1D` and `KERNEL_D_1D` (`gradients_separable_9x9`, strip height `STRIP_H = 64`) with replicated borders, rounded with `round_ties_even()` and clamped to `[i16::MIN, i16::MAX]` ([ADR-0040](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0040-filtre-dog-separable-f32.md)). Fixed per-pixel accumulation preserves bit-identical output between sequential (`-j 1`) and parallel (`-j N`) runs. *Precision note:* factoring the 2D sum into two 1D `f32` sums can differ by `~1e-6` (`1–2 ULP`), flipping at most `±1 LSB` on rare `.5` ties prior to `i16` quantization (`0.000000 px` center delta on `fixtures/golden/01.png` and `02.png`).
2. **Magnitude and thresholds**: rounded L2 norm `gx.hypot(gy).round_ties_even()`; normalized thresholds multiplied by `256.0`.
3. **NMS & 8-connected hysteresis**: OpenCV non-maximum suppression (`TG22`) followed by stack-based BFS propagation identical to `cvRecodedCanny`.
4. **Thinning**: two row-parallel passes via `LUT_THIN_1` and `LUT_THIN_2` (`thinning.cpp`), followed by zeroing the `1 px` border ([ADR-0039](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0039-correctifs-parite-algorithme-et-validation.md)).
5. **Indexing (`EdgePointCollection`)**: contiguous `Vec<EdgePoint>` storage + `Vec<u32>` grid (`u32::MAX` = empty cell, `4 B/px`).

### S3 — Field-Line Voting (`detect/vote.rs`)

1. **Bresenham field descent (`field_descent`)**: for each edge point, advances along the signed gradient (`dir = -1` for `before`, `dir = +1` for `after`) up to `dist_search` steps. After step 1, checks bounds, re-reads the gradient at the stepped pixel `(x, y)`, and updates direction if `dx2² + dy2² > thr_gradient_mag_in_vote` (without zero reversal); checks `collection.at` only from step 2 onward (ADR-0039). *(Note: upstream `Bresenham.cpp:76-77, 146-147` mistakenly re-reads `(p.x(), p.y())` at the start pixel.)*
2. **Alternating jump chain (`2N - 1` segments)**: at each jump, verifies `-g_a · g_b >= 0` (when `angle_voting == 0.0`) or `-g_a · g_b >= angle_voting * ||g_a|| * ||g_b||` (otherwise) and checks partial distance bounds (`ratio_voting`), casting a vote toward the inner endpoint if the full chain succeeds.
3. **Deterministic sorting**: seeds (`votes >= min_votes_to_select_candidate`) are stably sorted by descending vote count (`seeds.sort_by_key(|&a| Reverse(votes))`).

### S4 — Convex Linking, LMeDs, `Pcg32`, and Ellipse Growing (`detect/flow.rs`, `fitting.rs`)

1. **Convex linking (`edge_linking`)**: bidirectional tracing with per-seed local `processed` state (and deferred `processed_in`), sliding convexity window (`window_size_on_inner_elliptic_segment`), capped at `max(h/2, maximum_nb_seeds)` then truncated to `maximum_nb_candidates_loop_two` (`40`).
2. **LMeDs (`robust_outlier_removal_with_rng`)**:
   - Local `Pcg32` PRNG (`setseq_xsh_rr_64_32`, default seed `271_828`), zero global state ([ADR-0031](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0031-fitzgibbon-et-pcg32.md)).
   - Draws 5-point samples via `rand_5_k`, `5×5` solve, ellipse constraint `a*c - b² > 0`, axis ratio in `[0.04, 25.0]`, median `median_ref` (`v[v.len() / 2]`). Runs until `counter == 70` valid samples or `total_iters == 10_000` (degenerate conics do not increment `counter`).
3. **Ellipse growing & Fitzgibbon / Halir–Flusser (`fit_ellipse_points`)**:
   - Direct fit via centered scatter matrices `S1, S2, S3`, reduced matrix `M = C1⁻¹ * (S1 - S2 * S3⁻¹ * S2ᵀ)`, and eigenvector satisfying `4*a0*a2 - a1² > 0`.
   - Rasterized perimeter check (`rasterize_perimeter`, elliptical Bresenham) and quality `q <= 1.1`.

### S5 — Assembly and Geometric Validation (`detect/assemble.rs`, `flow.rs`)

- **Arc complement (`is_another_segment`)**: when `0.25 < quality < 0.70`, searches for the best complementary candidate within `flow_length * 2.5` (length ratio in `(0.666, 1.5)`).
- **Strict `add_candidate_flow_to_cctag`**: builds the `2N` concentric rings with no permissive fallback.
- **Filters**: `Params::rejects_for_insufficient_outer_points`, ratio `a / b ∈ [0.125, 8.0]`, membership in corridor `hull(outer_ellipse, 3.6)`.
- **Consistent pixel origin (ADR-0035)**: `shift = 0.0` at `pyramid_level == 0`, `shift = 0.5` only for `pyramid_level > 0` to center the S6 search.

### S6 — Full-Resolution Reprojection (`detect/reproject.rs`)

- For `pyramid_level > 0`, deduplicated horizontal scan of row `y_center` within corridor `hull(rescaled_outer, scale)` on the level-0 collection, filtering gradients opposing the center, unweighted LMeDs (`threshold = 20.0`, `max_size = 60`), and final Fitzgibbon refit.
- If S6 fails (`< 5` points or fit failure), keeps the marker with its rescaled ellipse, `center_img`, and `OuterPoint`s scaled to level 0 (`level_marker.scale`, ADR-0039).

### S7 — Conic Rectification, Optimization, and Orazio (`identify/`)

1. **Initial cuts & sub-pixel refinement (`cut.rs`)**: angular sort of up to `150` outer points (`OuterPoint` preserving the Canny gradient `(dx, dy)`), canonical projection `point_on_ellipse`, then sub-pixel refinement `outer_edge_refinement` via convolution with 3 Gaussian derivative kernels at scale `3√2 · scale`.
2. **Homography & grid optimization (`optimize.rs`)**: canonicalization of the outer ellipse and reconstruction of the plane → image homography `H(c)` from the candidate imaged center `c`. Multi-scale search on a conditioned `grid × grid` neighborhood (`grid = params.imaged_center_n_grid_sample`, default `5`): `optimize_one_step_batched_25` evaluates all 25 candidates in lock-step with hoisted `h_inv` per [ADR-0041](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0041-grid-search-lockstep-s7.md), while custom odd grid sizes (`!= 5`) fall back to `optimize_one_step_scalar`. Each iteration shrinks `neighbour_size` by `divisor = ((grid - 1) / 2).max(1)` while `neighbour_size * max_axis > 0.02` (up to `64` iterations; if `iterations == 0`, evaluates `cost_function` at the initial center). Cut signals use `params.sample_cut_length` samples (default `100`), resetting `cut.out_of_bounds` per candidate; the residual is normalized by median barcode amplitude (`quality = 1.0 / residual.max(1e-6)`, rejected if `residual > 2.7`).
3. **Robust Orazio distance (`orazio.rs`)**: adaptive estimation of black/white levels `(μ_b, μ_w)` and variance on the final 70% of each signal (`start = (signal.len() * 30) / 100`, i.e., `30..100` for `sample_cut_length = 100`). Starts cut matching at `begin_signal = 0.25` (3 crowns) or `0.26` (4 crowns), applies asymmetric penalty `d(s, digit)` and log-domain majority vote across cuts (`log-sum-exp`, ignoring non-finite `max_logp`), and classifies `Reliable` if `score > min_ident_proba`.
4. **Concentric ellipses & localization-only mode**: back-projection of the `2N - 1` bank circles via `C_img = Mᵀ * C_plan * M` where `M = H⁻¹`, then `Ellipse::from_conic` normalized via `computeParameters` ([ADR-0030](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0030-conique-normalisee.md)). When `do_identification == false`, identification is skipped and each marker returns `id: None`, `ellipses: [prepared.ellipse]`, an identity `homography`, `quality: scale * sum(normGradient)`, and `status: DetectionStatus::Unidentified`.
5. **2-pass deduplication (`pipeline.rs::update_markers`)**: applies `isEqual` twice (mutual inclusion inside a disk of radius `outer.a * 0.5`), keeping highest `quality` (on `Reliable` markers in identification mode, and also on `Unidentified` markers when `do_identification == false`), then deterministic sort by `(id, center.x, center.y)`.

---

## 2. Geometric Conventions & C++ Correspondence

| Aspect | `cctag-rs` | `alicevision/CCTag` | Note |
| :--- | :--- | :--- | :--- |
| **`Ellipse` invariants** | `a >= b > 0`, `angle ∈ (-π/2, π/2]` | Often `b >= a` (major axis on `y`) | `outer.a * 0.5` in Rust ≡ `outer.b() * 0.5` in C++ ([ADR-0007](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0007-representation-ellipse.md)). |
| **`DetectedMarker::homography`** | Image → Plane (row-major) | `_mHomography` stores Plane → Image; `H⁻¹` to back-project | `p_plane = H * p_img` in homogeneous coordinates. |
| **`DetectedMarker::id`** | **0-based** (`0..31` / `0..127`) | `CCTag::id()` is 0-based (`MarkerBank::identify()` is 1-based) | Aligned ([ADR-0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md)). |
| **Pixel origin at `L=0`** | OpenCV-consistent (`+0.0` at `L=0`) | `+0.5` at `L=0` (`// todo@Lilian`) vs. `+0.0` after S6 at `L>0` | Eliminates jump at `L=0` ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)). |

---

## 3. Intentional Deviations & Fixed Upstream Bugs vs. `alicevision/CCTag`

1. **Removal of `+0.5` at `L=0` ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)):** eliminates the systematic jump between `L=0` and `L>0`, reducing `L=0` ground-truth center error from `0.2488 px` (C++) to `0.0719 px` (Rust) across the 66-image 3-crown sweeps (`0.021–0.131 px` on `8×8` reference targets).
2. **S3 field-line gradient read fix (`detect/vote.rs` vs. `Bresenham.cpp:74-81, 144-151`):** `field_descent` reads the gradient at the stepped pixel `(x, y)`, whereas upstream `Bresenham.cpp` re-reads the origin `(p.x(), p.y())` (`8–13%` link differences even when S1/S2 match bit-for-bit, raising `225°` occlusion recall from `1/4` with `1 FP` in C++ to `4/4` with `0 FP` in Rust).
3. **S2 `1 px` border thinning clear (`canny.rs` vs. `thinning.cpp`, ADR-0039):** zeros the outer `1 px` frame border after pass 2 instead of leaving unthinned border edges (`thinning.cpp` skips `0` and `W-1`/`H-1` and leaves `_temp` borders uninitialized).
4. **Orazio `f64` log-domain & exact grid sampling (`identify/orazio.rs` vs. `Identification.cpp`):** prevents `exp(-distance) -> 0.0f` underflow overwrites on `std::map` (`distance > 104`) and computes `begin + i * step` cleanly instead of accumulating `x += stepX` (which drifts to `0.49999976 < 0.5` at `i = 33`, flipping `1.0 / 2.0 <= x`).
5. **Bit-exact determinism & memory bounds (ADR-0036, `Types.cpp` vs. `pipeline.rs`):** sequential per-image `Pcg32`, ordered reductions, and level-sized `EdgePointCollection` avoid upstream TBB/`thread_local pcg32` races (`1.29–1.45 px` run-to-run jitter) and upstream `_processedIn[i/4]`/`w*h/8+4` partial zeroing on dense noisy edge maps.
6. **`5×5` solver conditioning in LMeDs (`Vote.cpp:480`):** on noisy high-resolution arcs (`24 MP`), `nalgebra::Matrix5::lu()` and the C++ solver can diverge by 1 ULP and shift the `Pcg32` sequence on subsequent candidates.
