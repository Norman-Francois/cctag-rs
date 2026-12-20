# ADR-0036 — Deterministic CPU parallelism (`rayon`) and 24 MP memory control

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

In single-core sequential mode, a `6016×4000` DSLR photo (24 MP, 4 pyramid
levels) took `~7.06 s` (including JPEG decoding), and phase 8 of the technical
architecture planned deterministic `rayon` parallelism.

An initial naive attempt at unbounded batch parallelism on `12` threads
exhausted the machine's `16 GiB` of RAM:
- `pipeline.rs` simultaneously kept `maps[0..3]` (`map.clone()`, `336 MB` at
  level 0) and `collections[0].clone()` (`304 MB`).
- `EdgePointCollection::grid` stored `Vec<Option<EdgeId>>` (`8 B/px` = `192 MB`
  at level 0).
- `canny` kept all its intermediate buffers (`mag`, `edges`, `dx_i`, `dy_i`,
  `map`) allocated until the end.
- Rayon launched up to `N_threads` images in parallel (`~1.2–1.5 GB/image`).

## Decision

### 1. Configurable Rust API and Cargo feature
- Cargo feature **`parallel`** (enabled by default, `default = ["parallel"]`,
  can be disabled with `--no-default-features` to compile without `rayon`).
- **`Params::num_threads: Option<usize>`** (`None` = auto/all cores, `Some(1)`
  = pure sequential, `Some(n)` = dedicated pool of `n` threads; `Some(0)`
  rejected by `Params::validate()`).
- **`Params::max_concurrent_images: usize`** (default `2`, validated `>= 1`)
  bounding the number of images processed concurrently in batch mode.
- **`detect_batch` / `detect_batch_with_bank`** in `cctag_core`: process
  `images.chunks(params.max_concurrent_images)` via `par_iter()` inside a
  single Rayon pool (no nested pools thanks to
  `rayon::current_thread_index().is_some()` in `parallel::run_with_threads`).

### 2. Strictly bit-for-bit deterministic intra-image parallelism
- **S1 (`pyramid.rs::downsample_2`)**: precomputed `fx` table, raw `as_raw()`
  access, row-level parallelism (`par_chunks_mut`).
- **S2 (`canny.rs`)**: `filter_9x9` parallelized by rows with a bounds-check-free
  interior fast path while preserving the **exact `(ky, kx)` order of `f32`
  additions** (0 ULP difference); row-level parallelism for `mag`, `thin`, and
  output vector construction.
- **S3 (`vote.rs`)**: loop 1 (`before`, `after`) parallelized by `EdgeId`;
  loop 2 (`vote_for_point`) computed in parallel then **reduced sequentially in
  exact `0..n` order** into `voters`, `flow_length`, and `seeds`.
- **S6–S7 (`pipeline.rs`)**: S6 (`prepare_marker`) remains sequential to
  preserve the `Pcg32` stream, then S7 (`identify_prepared`, read-only) is
  parallelized over the prepared candidates.

### 3. Memory footprint control
- `EdgePointCollection::grid` changes from `Vec<Option<EdgeId>>` (`8 B/px`) to
  `Vec<u32>` with sentinel `u32::MAX` (`4 B/px`, `-96 MB` at level 0 for 24 MP).
- `canny` immediately drops `map`/`stack`, `edges`, `mag`, `dx_i`, and `dy_i`
  as soon as they are no longer needed.
- `pipeline.rs` processes levels `L-1 .. 0` sequentially, keeping only the
  fallback `OuterPoint`s of retained markers, drops `EdgeMap` immediately after
  voting (`-336 MB` at L0), and drops `pyramid` and `level0` before S7.

### 4. Batch CLI (`cctag-cli`)
- `-i, --input <PATH>...` accepts files or directories (optional
  `--recursive`).
- `-j, --jobs <N>` (alias `--threads`, `0` = auto, `1` = sequential).
- `--max-concurrent-images <K>` (alias `--concurrent-images`, default `2`).
- `--layers <N>` and `--stats` (wall time, RSS/reliable markers on `stderr`),
  with full backward compatibility in single-file mode.

## Consequences (measured on 24 MP images, 12-thread CPU)

- **Bit-for-bit identity**: `detect(&img, &Some(1)) == detect(&img, &Some(4)) == detect(&img, &None)`
  verified on synthetic tests, `01.png`/`02.png`, and 24 MP images (`diff -q`
  on JSON: 0 byte difference).
- **Single 24 MP image (including JPEG decoding)**:
  - `-j 1`: `~7.06 s` | peak RSS `~759 MiB`
  - `-j 4`: `~2.73 s` (`2.59×`) | peak RSS `~737 MiB`
  - `-j 0` (auto 12 cores): **`~2.10 s` (`3.37×`)** | peak RSS **`~760 MiB`**
- **24 MP batch (`-j 0 --max-concurrent-images 2`)**: **`~1.45 s/image`**
  (`~5×` faster than sequential) with peak RSS kept under **`~2.45 GiB`**.
- **Trade-off**: `max_concurrent_images = 2` caps RAM below `~2.5 GiB` on a
  24 MP batch at the cost of a slight barrier effect between chunks of 2
  images, adjustable via CLI or `Params`.
