> **Note**: English reference documentation (last synchronized: 2026-12-20).

# Algorithm & Internal Architecture (`cctag-core`)

This document details the mathematical foundations, geometric conventions, multi-core determinism engineering, and memory management of the **S1–S7** pipeline in `cctag-core`.

---

## 1. Overview of the S1–S7 Pipeline

```mermaid
flowchart LR
    IMG["Grayscale image (u8)"] --> S1["S1 · INTER_LINEAR pyramid"]
    S1 -->|"L = L-1 .. 0"| S2["S2 · Canny 9×9 + Thinning LUT"]
    S2 --> S3["S3 · Bresenham vote (2N-1 jumps)"]
    S3 --> S4["S4 · Convex linking + LMeDs (Pcg32) + Fitzgibbon"]
    S4 --> S5["S5 · Assembly + addCandidateFlowtoCCTag"]
    S5 -->|"drop EdgeMap & pyramid"| S6["S6 · Level 0 reprojection (hull + LMeDs)"]
    S6 -->|"drop level0"| S7["S7 · Cuts + Homography grid + Orazio (parallel)"]
    S7 --> DEDUP["2-pass dedup (isEqual on major axis)"]
    DEDUP --> OUT["Vec<DetectedMarker> (0-based IDs)"]
```

---

## 2. Mathematical Detail and Per-Stage Implementation

### S1 — Bilinear Pyramid (`crates/cctag-core/src/image/pyramid.rs`)

- Builds `L` levels (`levels[0]` = copy of the source image, `scale = 2^level`).
- Factor-of-2 downsampling matching `cv::resize(..., cv::INTER_LINEAR)` (including for odd dimensions):

$$s_x = \frac{W_{\text{src}}}{W_{\text{dst}}}, \qquad f_x(x) = (x + 0.5) s_x - 0.5$$

- Precomputes the `fx` table across columns and parallelizes over rows (`par_chunks_mut`), using `round_ties_even()` rounding for exact identity with C++ S1.

### S2 — Canny 9×9, L2 Magnitude, and Thinning (`crates/cctag-core/src/image/canny.rs`, `edges.rs`)

1. **9×9 filtering**: correlation with `KERNEL_DX` (and its transpose `KERNEL_DY`) with replicated borders, saturating to `i16`. Non-zero multiplications/additions follow **strictly the order `(ky in -4..=4, kx in -4..=4)`** to guarantee `0 ULP` `f32` difference between sequential and parallel execution.
2. **Magnitude and thresholds**: rounded $L_2$ norm `gx.hypot(gy).round_ties_even()`; normalized thresholds multiplied by `256.0`.
3. **NMS & 8-connected hysteresis**: OpenCV non-maximum suppression (`TG22`) followed by stack-based BFS propagation identical to `cvRecodedCanny`.
4. **Thinning**: two row-parallel passes via the `LUT_THIN_1` and `LUT_THIN_2` tables (`thinning.cpp`), followed by zeroing the `1 px` border (`ADR-0039`).
5. **Indexing (`EdgePointCollection`)**: contiguous `Vec<EdgePoint>` storage + `Vec<u32>` grid (`u32::MAX` = empty cell, `4 B/px`).

### S3 — Field-Line Voting (`crates/cctag-core/src/detect/vote.rs`)

1. **Bresenham field descent (`field_descent`)**: for each edge point, advances along the signed gradient (`dir = -1` for `before`, `dir = +1` for `after`) up to `dist_search` steps. After the 1st step, checks bounds, re-reads the gradient at the new pixel `(x, y)`, and updates the direction if $dx_2^2 + dy_2^2 > \text{thr\_gradient\_mag\_in\_vote}$ (without zero reversal); checks `collection.at` only from the 2nd step onward (100% parity with `Bresenham.cpp`, ADR-0039).
2. **Alternating jump chain (`2N - 1` segments)**: at each jump, verifies `-g_a · g_b >= 0` (if `angle_voting == 0.0`) or `-g_a · g_b >= angle_voting * ||g_a|| * ||g_b||` (otherwise) and checks the partial distance bounds (`ratio_voting`), then casts a vote toward the inner endpoint if the full chain succeeds.
3. **Deterministic sorting**: *seeds* (`votes >= min_votes_to_select_candidate`) are stably sorted by descending vote count (`seeds.sort_by_key(|&a| Reverse(votes))`).

### S4 — Convex Linking, LMeDs, `Pcg32`, and Ellipse Growing (`crates/cctag-core/src/detect/flow.rs`, `fitting.rs`)

1. **Convex linking (`edge_linking`)**: bidirectional tracing with per-seed local `processed` state (and deferred `processed_in`), sliding convexity window (`window_size_on_inner_elliptic_segment`), capped at `max(h/2, maximum_nb_seeds)` then truncated to `maximum_nb_candidates_loop_two` (`40`).
2. **LMeDs (`robust_outlier_removal_with_rng`)**:
   - Local `Pcg32` PRNG (`setseq_xsh_rr_64_32`, default seed `271_828`), with no global state ([ADR-0031](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0031-fitzgibbon-et-pcg32.md)).
   - Draws 5-point samples via `rand_5_k`, `5×5` solve, ellipse constraint $a c - b^2 > 0$, axis ratio in `[0.04, 25.0]`, median `median_ref` (`v[v.len() / 2]`). On a degenerate conic, `counter` is not incremented (with a safety bound `total_iters < 10_000`).
3. **Ellipse growing (`ellipse_growing`)** & **Fitzgibbon/Halir-Flusser (`fit_ellipse_points`)**:
   - Direct fit via centered scatter matrices $S_1, S_2, S_3$, reduced matrix $M = C_1^{-1}(S_1 - S_2 S_3^{-1} S_2^T)$, and eigenvector satisfying $4 a_0 a_2 - a_1^2 > 0$.
   - Rasterized perimeter check (`rasterize_perimeter`, elliptical Bresenham algorithm) and quality `q <= 1.1`.

### S5 — Assembly and Geometric Validation (`crates/cctag-core/src/detect/assemble.rs`, `flow.rs`)

- **Arc complement (`is_another_segment`)**: if `0.25 < quality < 0.70`, searches for the best other candidate within `flow_length * 2.5` (length ratio in `(0.666, 1.5)`).
- **Strict `add_candidate_flow_to_cctag`**: builds the `2N` concentric rings with no permissive fallback.
- **Filters**: `PARAMS::rejects_for_insufficient_outer_points`, ratio `a / b ∈ [0.125, 8.0]`, membership in the corridor `hull(outer_ellipse, 3.6)`.
- **Consistent pixel origin (ADR-0035)**: `shift = 0.0` at `pyramid_level == 0`, `shift = 0.5` only for `pyramid_level > 0` to center the S6 search.

### S6 — Full-Resolution Reprojection (`crates/cctag-core/src/detect/reproject.rs`)

- For `pyramid_level > 0`, deduplicated horizontal scan of row `y_center` within the corridor `hull(rescaled_outer, scale)` on the level `0` collection (`level0`), filtering gradients opposing the center, unweighted LMeDs (`threshold = 20.0`, `max_size = 60`), and final Fitzgibbon refit.
- If S6 fails (`< 5` points or fit failure), keeps the marker with its rescaled ellipse, its `center_img`, and its `OuterPoint`s from the original level scaled to level 0 (`level_marker.scale`, ADR-0039).

### S7 — Conic Rectification, Optimization, and Orazio (`crates/cctag-core/src/identify/`)

1. **Initial cuts and refinement (`cut.rs`)**: angular sort of up to `150` outer points (`OuterPoint` preserving the true Canny gradient `(dx, dy)`), canonical projection `point_on_ellipse`, then sub-pixel refinement `outer_edge_refinement` via convolution with 3 Gaussian derivative kernels at scale `3√2 · scale`.
2. **Homography & grid optimization (`optimize.rs`)**:
   - Canonicalization of the outer ellipse and reconstruction of the plane → image homography $H(c)$ from the candidate imaged center $c$.
   - Multi-scale search on a conditioned $5×5$ grid minimizing inter-cut variance of the rectified signals (`params.sample_cut_length` samples/cut, default `100`, resetting `cut.out_of_bounds` for each candidate); residual normalized by the median barcode amplitude (`quality = 1 / residual`, rejected if `residual > 2.7`).
3. **Robust Orazio distance (`orazio.rs`)**:
   - Adaptive estimation of black/white levels $(\mu_b, \mu_w)$ and variance on the signal tail (`30..`).
   - Asymmetric penalty $d(s, \text{digit})$ and log-domain majority vote across cuts (`log-sum-exp`, ignoring any cut with non-finite `max_logp`), classified `Reliable` if `score > min_ident_proba`.
4. **Concentric ellipses**: back-projection of the `2N - 1` circles from the bank via $C_{\text{img}} = M^T C_{\text{plan}} M$ where $M = H^{-1}$, then `Ellipse::from_conic` normalized via `computeParameters` ([ADR-0030](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0030-conique-normalisee.md)).
5. **2-pass deduplication (`pipeline.rs::update_markers`)**: applies `isEqual` twice (mutual inclusion test within a disk of radius `outer.a * 0.5`), keeping the highest `quality` (on `Reliable` markers in identification mode, and also on `Unidentified` markers when `!do_identification`), then deterministic sort by `(id, center.x, center.y)`.

---

## 3. Geometric Conventions and C++ Correspondence

| Aspect | `CCTag_Rust` | `alicevision/CCTag` | Note |
| :--- | :--- | :--- | :--- |
| **`Ellipse` invariants** | `a >= b > 0`, `angle ∈ (-π/2, π/2]` | Often `b >= a` (major axis on `y`) | `outer.a * 0.5` in Rust ≡ `outer.b() * 0.5` in C++ ([ADR-0007](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0007-representation-ellipse.md)). |
| **`DetectedMarker::homography`** | Image → Plane (row-major) | `_mHomography` stores Plane → Image; `H^-1` to back-project | Formula: `p_plan = H * p_img` in homogeneous coordinates. |
| **`DetectedMarker::id`** | **0-based** (`0..31` / `0..127`) | `CCTag::id()` is 0-based (`MarkerBank::identify()` is 1-based) | Aligned ([ADR-0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md)). |
| **Pixel origin at `L=0`** | OpenCV-consistent (`+0.0` at `L=0`) | `+0.5` at `L=0` (`// todo@Lilian`) vs `+0.0` after S6 at `L>0` | Improves center accuracy at `L=0` ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)). |

---

## 4. Bit-Exact Determinism and 24 MP Memory Management

To parallelize via `rayon` without ever breaking floating-point determinism or exhausting RAM ([ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md)):

1. **Floating-point addition order**: in `filter_9x9` (S2), threads operate on disjoint rows, and each pixel accumulates the exact same weights in `(ky, kx)` order.
2. **Ordered reduction**: in S3 (`vote`), `vote_for_point` runs in parallel over `0..n`, while aggregation into `voters`, `flow_length`, and `seeds` runs sequentially in ascending `id = 0..n` order.
3. **Isolated PRNG stream**: `S4`, `S5`, and `S6` sequentially consume a single `Pcg32` per image; `S7` (`identify_prepared`) is then purely read-only and parallelized over prepared candidates.
4. **Controlled RAM budget at 24 MP (`6016×4000`)**:
   - `EdgePointCollection::grid` compacted to `4 B/px` (`u32::MAX` sentinel): `-96 MB` at level 0.
   - Zero `EdgeMap::clone()` or `collections[0].clone()` in `pipeline.rs` (`-640 MB`).
   - Explicit drop of `map`/`stack`, `edges`, `mag`, `dx_i`/`dy_i`, `EdgeMap` (after voting), `pyramid`, and `level0` (before S7).
   - Batch bounded by `Params::max_concurrent_images` (default `2`): peak RSS **`~760 MiB`** on 1 24 MP photo and **`~2.45 GiB`** in parallel batched processing (`~1.45 s/image` on 12 cores).

---

## 5. Intentional Deviations vs `alicevision/CCTag` and Measured Accuracy

1. **Removal of `+0.5` at `L=0` ([ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md))**: eliminates the systematic jump between `L=0` and `L>0`, reducing error on synthetic ground truth to **`0.021–0.131 px`**.
2. **`5×5` solver conditioning in LMeDs (`Vote.cpp:480`)**: on noisy high-resolution arcs (`24 MP`), `nalgebra::Matrix5::lu()` and the C++ solver can diverge by 1 ULP and shift the `Pcg32` sequence on subsequent candidates. Parity remains complete on the official fixtures (`11/11`), and accuracy on synthetic ground truth is `0.021–0.131 px`.
