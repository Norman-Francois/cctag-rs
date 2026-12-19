# Parameters Reference (`Params`)

`Params` contains all **33 detection parameters**, mirroring `alicevision/CCTag`'s `Parameters` struct plus explicit CPU/memory controls (`num_threads`, `max_concurrent_images`). There are no hidden global overrides (ADR-0004).

All fields can be serialized/deserialized as JSON (`cctag init-config`, `cctag detect --config params.json`, Python `Params.to_json()` / `Params.from_json()`, Rust `serde`).

---

## 1. Complete Reference (All 33 Fields)

### Pyramid & Target

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `n_crowns` | `usize` | `3` | Must be `3` (`0..=31`) or `4` (`0..=127`). |
| `number_of_multires_layers` | `usize` | `4` | Must be `>= 1`. Number of pyramid layers built. |
| `number_of_processed_multires_layers` | `usize` | `4` | Must satisfy `1 <= processed <= built`. |

### Canny Edge Detection (S2)

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `canny_thr_low` | `f32` | `0.01` | Finite, `>= 0.0`, strictly `< canny_thr_high`. |
| `canny_thr_high` | `f32` | `0.04` | Finite, strictly `> canny_thr_low`. |
| `max_edges` | `u32` | `20_000` | *Compatibility only* — kept for JSON/API parity with upstream CCTag; unused in the current implementation. |

### Voting on Field Lines (S3)

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `dist_search` | `usize` | `30` | Maximum search distance along a field line, in pixels. |
| `thr_gradient_mag_in_vote` | `i32` | `2500` | Minimum squared gradient magnitude during voting. |
| `angle_voting` | `f32` | `0.0` | Maximum angle cosine threshold between consecutive gradients (`0.0` = CCTag default). |
| `ratio_voting` | `f32` | `4.0` | Maximum distance ratio between consecutive crown edge points during voting. |
| `average_vote_min` | `f32` | `0.0` | Minimum average vote threshold. |
| `min_votes_to_select_candidate` | `usize` | `3` | Minimum votes for an edge point to become a seed. |
| `maximum_nb_seeds` | `usize` | `500` | Seed budget cap (floor of `max(height / 2, maximum_nb_seeds)`). |

### Flow Linking, LMeDs & Fitzgibbon Fitting (S4–S6)

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `maximum_nb_candidates_loop_two` | `usize` | `40` | Maximum candidates kept after the first loop. |
| `min_points_segment_candidate` | `usize` | `10` | Minimum edge points required to keep a segment candidate. |
| `window_size_on_inner_elliptic_segment` | `usize` | `20` | Linking window size on the inner elliptic segment. |
| `thr_median_distance_ellipse` | `f32` | `3.0` | Maximum median contour distance to accept a fitted ellipse. |
| `thresh_robust_estimation_of_outer_ellipse` | `f32` | `30.0` | LMeDs outlier rejection threshold for the outer ellipse. |
| `ellipse_growing_elliptic_hull_width` | `f32` | `2.3` | Elliptic hull half-width during ellipse growing. |
| `search_for_another_segment` | `bool` | `true` | Search for a complementary second arc when candidate quality is intermediate (`0.25..0.70`). |

### Identification & Sub-Pixel Refinement (S7)

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `do_identification` | `bool` | `true` | Run Orazio identification (S7). Set `false` for localization-only mode. |
| `n_samples_outer_ellipse` | `usize` | `150` | Number of points sampled along the outer ellipse. |
| `num_cuts_in_ident_step` | `usize` | `22` | Number of radial cuts selected during identification. |
| `num_samples_outer_edge_points_refinement` | `usize` | `20` | Must be `>= 2`. Samples used for sub-pixel outer-edge refinement. |
| `cuts_selection_trials` | `usize` | `500` | *Compatibility only* — kept for JSON/API parity; unused in the current implementation. |
| `sample_cut_length` | `usize` | `100` | Must be `>= 2`. Length of each rectified radial cut in samples. |
| `imaged_center_n_grid_sample` | `usize` | `5` | Must be **odd and `>= 5`**. Side length of the center-refinement search grid. |
| `imaged_center_neighbour_size` | `f32` | `0.20` | Finite and `> 0.0`. Relative size of the search grid vs major axis. |
| `min_ident_proba` | `f32` | `1e-6` | Minimum identification probability required for `DetectionStatus::Reliable`. |
| `use_lm_dif` | `bool` | `true` | *Compatibility only* — kept for JSON/API parity; unused in the current implementation. |

### Resources, Parallelism & Determinism

| Field | Type | Default | Constraint / Notes |
| :--- | :---: | :---: | :--- |
| `seed` | `u64` | `271_828` | Local `Pcg32` PRNG seed ensuring bit-exact determinism (ADR-0005). |
| `num_threads` | `Option<usize>` | `None` | `None` = auto (all cores), `Some(1)` = sequential, `Some(n)` = `n` threads. `Some(0)` is rejected by `validate()`. |
| `max_concurrent_images` | `usize` | `2` | Must be `>= 1`. Maximum images processed concurrently in batch mode. |

---

## 2. Built-in Presets Summary

| Preset | CLI Flag | Rust / Python Constructor | Changes vs `Default` |
| :--- | :--- | :--- | :--- |
| **Default** | `--preset default` | `Params::three_crowns()` / `four_crowns()` | Standard upstream defaults (`n_crowns = 3` or `4`). |
| **Low contrast** | `--preset low-contrast` | `Params::for_low_contrast(n)` | `canny_thr_low = 0.005`, `canny_thr_high = 0.02`, `thr_gradient_mag_in_vote = 1200`. |
| **Large markers** | `--preset large-markers` | `Params::for_large_markers(n)` | `number_of_multires_layers = 5`, `number_of_processed_multires_layers = 5`. |
| **Low memory** | `--preset low-memory` | `Params::low_memory(n)` | `max_concurrent_images = 1`. |
| **Localize only** | `--preset localize-only` | `Params::localize_only(n)` | `do_identification = false`. |

---

## 3. Troubleshooting & Tuning Recipes

### "My marker isn't detected at all"

1. Run with `--debug-dir ./debug --all` (CLI) to check whether the candidate was **missed geometrically** or **found as `Unidentified`**.
2. If it does **not** appear even with `--all`:
   - Too small (`< 50 px` outer perimeter, `~16 px` diameter): move closer or increase focal length.
   - Too large (`> 250 px` radius on 24 MP): try `--preset large-markers` (`--layers 5` or `6`).
   - Low contrast / hazy / 12-bit TIFF: try `--normalize-16bit` and `--preset low-contrast`.
3. If it appears as **`Unidentified`**:
   - Check the white guard margin around the outer black ring (≥ 20–30% of outer radius).
   - Check for specular glare, motion blur wiping out inner crowns, or wrong `-n` (`3` vs `4`).
   - Only as a last resort, slightly lower `min_ident_proba` (watch for false positives).

### "I get false positives"

- Keep `reliable_only` / default CLI filtering enabled (do not pass `--all` in production).
- Raise `min_ident_proba` slightly (e.g., `1e-5`) and/or tighten `canny_thr_low` / `canny_thr_high`.
- Confirm `n_crowns` matches your printed targets (`3` for `0..=31`, `4` for `0..=127`).

### "Low contrast or dark indoor shots"

```bash
cctag detect -i indoor.jpg --preset low-contrast --debug-dir ./debug
```

If using 12-bit or 14-bit scientific TIFF/PNG files, add `--normalize-16bit`.

### "Huge close-up marker"

```bash
cctag detect -i closeup.jpg --preset large-markers --layers 6
```

Each extra pyramid layer halves image dimensions again, allowing `dist_search = 30` to span twice as many full-resolution pixels.

### "My machine swaps / freezes on 24+ MP batches"

```bash
cctag detect -i ./survey_24mp --preset low-memory -j 4
```

Setting `max_concurrent_images = 1` keeps peak RAM near `~760–800 MiB` on 24 MP photos while still parallelizing *inside* each image across your CPU threads.
