# Benchmarking & Comparing with `alicevision/CCTag`

This guide shows how to benchmark **`cctag-rs`** against upstream **`alicevision/CCTag` (`./detection`)** or track performance across commits using:

1. **Your own real-world images** (directories, file lists, 8-bit or 16-bit captures);
2. **Challenging synthetic suites** with exact sub-pixel ground truth (projective tilt, motion blur, Gaussian blur/noise, occlusion, clipping, radial distortion, false-positive textures, and 12–24 MP multi-marker scaling);
3. **A reproducible Docker image** containing both `cctag` (Rust) and `./detection` (C++), requiring zero host OpenCV/Eigen/Boost setup.

---

## Prerequisites

For host runs without Docker:

- Built Rust release CLI (`cargo build --release -p cctag-cli`, creating `target/release/cctag`);
- Python `>= 3.9` with `numpy` and `pillow` (`python3 -m pip install numpy pillow`);
- Optional: compiled `alicevision/CCTag` `./detection` binary (`--cpp-bin`) for side-by-side parity and speed comparisons, and `cctag-rs` Python wheel (`--in-process` zero-I/O timings).

---

## 1. Benchmark Your Own Dataset (User Photos)

Run `scripts/bench/benchmark.py` against any folder or image list:

```bash
# Benchmark cctag-rs alone on a folder (plus bit-for-bit determinism check)
python3 scripts/bench/benchmark.py \
  --input /path/to/my_photos --recursive \
  --n-crowns 3 --threads 4 --runs 5 --check-determinism \
  --out-dir bench_results/my_survey
```

To compare **side-by-side against upstream C++ `./detection`** and render annotated PNG overlays whenever the two detectors diverge:

```bash
python3 scripts/bench/benchmark.py \
  --input /path/to/my_photos --recursive \
  --cpp-bin /path/to/CCTag/build/detection \
  --n-crowns 3 --warmup 1 --runs 5 --save-diffs \
  --out-dir bench_results/ab_survey
```

To separate disk I/O and PNG/JPEG decoding from **pure `cctag-core` algorithm throughput**, add `--in-process`. It reuses one `cctag.Detector` per `(n_crowns, layers)` group and calls `detect_batch()` directly on preloaded NumPy frames (`in_process_batch` mode).

### Interpreting A/B Parity & C++ Non-Determinism

When comparing `cctag-rs` against `alicevision/CCTag` (`./detection`), expect three proven, structural sources of divergence:

1. **`Level = 0` vs `Level > 0` pixel origin (`ADR-0035`):** upstream `alicevision/CCTag` adds `(+0.5, +0.5)` to `L=0` outer ellipses (`CCTag.hpp:89`), whereas `cctag-rs` uses OpenCV's consistent pixel-center frame across all levels ([ADR-0035](../explanation/design-decisions.md)). On `L > 0` (`S6` reprojection), sub-pixel agreement is close (`0.1419 px` vs `0.1374 px` median GT error on 3-crown sweeps); at `L = 0`, `cctag-rs` removes the `~0.25 px` upstream bias (`0.0719 px` vs `0.2488 px` GT median error).
2. **Upstream C++ non-determinism across runs:** `./detection` runs three shared-state `tbb::parallel_for` loops (`Detection.cpp`) with `thread_local pcg32` (`Statistic.cpp`), causing run-to-run variation on degraded or border-clipped targets (for example: `1.29 px` jitter on `fixtures/golden/01.png` `#16` across 3 consecutive C++ runs, `1/4` to `3/4` recall swings on `sweep_noise_c3_s80`, and `1.45 px` jitter on `sweep_motion_c3_len36`). `cctag-rs` is **bit-exact deterministic** regardless of thread count (`-j 1` or `-j N`). Run `--runs` multiple times or re-run C++ before treating borderline differences as regressions.
3. **Proven S2/S3/S7 algorithmic differences on stress cases:**
   - **S3 field-line gradient fix (`vote.rs` vs `Bresenham.cpp`):** upstream `Bresenham.cpp` re-reads the gradient at the starting pixel `(p.x(), p.y())` after the first step instead of the stepped pixel `(x, y)`. Fixing this yields `4/4` (`0 FP`) vs C++ `1/4` (`1 FP`) on `sweep_occ_c3_225deg`, while extreme `80°` tilt (`sweep_tilt_c3_80deg`) sits on single-point thresholds (`247` vs `248` outer points, `children < 10`).
   - **S2 `1 px` border thinning (`ADR-0039`):** `cctag-rs` clears the `1 px` frame border after thinning (`canny.rs`), whereas C++ `thinning.cpp` leaves unthinned edge pixels on row/column `0` and `W-1/H-1`, occasionally saving markers clipped `> 50%` off-frame (`sweep_clip_c3_55pct` at `L2`, albeit with `1.15 px` GT error).
   - **S7 Orazio precision & `residual > 2.7`:** C++ `x += stepX` drifts to `0.49999976f < 0.5f` at cut sample `i = 33` (flipping `1.0 / 2.0 <= x` for half of 3-crown IDs such as `id=0, 18, 20`) and underflows `exp(-distance)` above `distance ~ 104`, while `cctag-rs` computes `begin + i * step` cleanly and evaluates scores in `f64` log-domain (`log-sum-exp`). Under `σ = 80` noise (`sweep_noise_c3_s80`), clean S6 detections can fail just above `residual > 2.7` (`2.72–2.74`).

### Reference A/B Results (`76f79a2` C++ CPU vs `cctag-rs`)

Measured on `12th Gen Intel(R) Core(TM) i5-1235U` (12 CPUs, Linux, `threads = auto`) using [`docker/Dockerfile.benchmark`](https://github.com/Norman-Francois/cctag-rs/blob/master/docker/Dockerfile.benchmark):

| Benchmark | Engine | Median Wall | Speedup | Peak RSS | Accuracy / Parity |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **`golden` (`01.png`, `02.png`, `1920×1440`)** | `cctag-rs` | **`159.8 ms`** (`34.6 MP/s`) | **`5.06×`** | `152.0 MB` | `11/11` reliable, `0` ID mismatches |
| *(2 images, 11 markers)* | `alicevision/CCTag` | `808.3 ms` (`6.84 MP/s`) | `1.00×` | `132.7 MB` | Median Δ `0.195 px` (`L=0`: `0.188 px`; `#16` C++ jitters `0.04–1.27 px`) |
| **`sweeps` 3-crown (`66` images, `264` GT)** | `cctag-rs` | **`1821.0 ms`** (`10.77 MP/s`) | **`10.00×`** | **`66.1 MB`** | **`209 TP, 0 FP`**, precision **`100.00%`**, GT median **`0.0920 px`** (`L=0`: `0.0719 px`) |
| *(10 single-axis stress sweeps)* | `alicevision/CCTag` | `18214.9 ms` (`1.08 MP/s`) | `1.00×` | `135.4 MB` | `211 TP, 1 FP`, precision `99.53%`, GT median `0.2266 px` (`L=0`: `0.2488 px`) |

*(C++ detection counts on borderline sweeps vary slightly across runs due to TBB scheduling.)*

---

## 2. Benchmark Challenging Synthetic Suites

Generate PNG datasets with exact ground truth (`ground_truth.json`), or run generation + benchmarking in one step:

| Suite | Scope | Typical Use |
| :--- | :--- | :--- |
| `--suite quick` | Clean 3/4-crown, tilt `60°`, motion blur, noise, occlusion, 1080p | Smoke checks (~seconds) |
| `--suite sweeps` | Calibrated 4-marker single-axis curves (`tilt` to `84°`, `radius`, `blur`, `motion`, `noise`, `occlusion` to `270°`, noisy `contrast`, dark-surround `margin`, 4-border `clip`, quadrant `k1`) | Expose exact breakdown thresholds vs C++ |
| `--suite stress` | Combined hard degradation, vignette, specular glare, textured background, 12-bit-in-16-bit | Worst-case photometric stress |
| `--suite false-positives` | Fractal textures, checkerboards, invalid concentric rings (`0` valid tags) | Verify zero false alarms |
| `--suite scaling` | `1080p` (`12` tags), `12 MP` (`24` tags), `24 MP` (`36` tags) on textured scenes | Real CPU/RAM scaling |
| `--suite all` | Complete synthetic battery (including critical 4-crown IDs) | Full regression evaluation |

### Generate Once, Run Everywhere

```bash
# 1. Generate synthetic dataset + ground_truth.json
python3 scripts/bench/generate_dataset.py \
  --suite sweeps --crowns both --out bench_datasets/sweeps

# 2. Evaluate cctag-rs (and optionally C++ ./detection) on the generated PNGs
python3 scripts/bench/benchmark.py \
  --dataset bench_datasets/sweeps/ground_truth.json \
  --cpp-bin /path/to/detection \
  --save-diffs --out-dir bench_results/sweeps
```

Every run writes four files inside `--out-dir`:

- `report.html` — self-contained interactive report (KPI cards, inline SVG recall/error curves, category-filterable breakdown table with `Non-Reliable` (`U`/`NSC`/`Rej`) failure reasons, and visual diff gallery)
- `results.json` — full machine-readable metrics + host/CPU/rustc environment metadata
- `per_image.csv` — per-frame timings, counts, and center errors
- `summary.md` — Markdown tables ready for issues or pull requests

---

## 3. Baseline Tracking Across Commits

Save a baseline before making changes and compare after:

```bash
# Save baseline on current branch
python3 scripts/bench/benchmark.py --suite quick --save-baseline /tmp/base.json

# Compare after optimization or refactor
python3 scripts/bench/benchmark.py --suite quick --compare-baseline /tmp/base.json
```

---

## 4. Zero-Setup Docker Benchmark (`cctag` vs C++ `./detection`)

If you do not want to compile Boost, Eigen, OpenCV, and `alicevision/CCTag` locally, build the optional benchmark container from [`docker/Dockerfile.benchmark`](https://github.com/Norman-Francois/cctag-rs/blob/master/docker/Dockerfile.benchmark). It compiles `alicevision/CCTag` (pinned to commit `76f79a2`, CPU-only Release), builds the minimal headless JSON wrapper [`docker/cctag_cpp_oracle.cpp`](https://github.com/Norman-Francois/cctag-rs/blob/master/docker/cctag_cpp_oracle.cpp) (`/opt/cctag-cpp/bin/detection`), and bundles `cctag` + `scripts/bench/`:

```bash
docker build -f docker/Dockerfile.benchmark -t cctag-rs-bench .

# Run A/B benchmark on your own local photos
docker run --rm \
  -v "$PWD/my_photos:/data/input:ro" \
  -v "$PWD/bench_results:/data/out" \
  cctag-rs-bench --input /data/input --recursive -n 3 --save-diffs --out-dir /data/out

# Run synthetic sweeps inside the container
docker run --rm -v "$PWD/bench_results:/data/out" \
  cctag-rs-bench --suite sweeps --crowns-suite 3 --save-diffs --out-dir /data/out
```

---

## 5. Developer `just` Shortcuts & `Criterion` Benchmarks

If you use [`just`](https://github.com/casey/just), convenience recipes wrap dataset generation, end-to-end benchmarking, Python suite validation (`pytest`, `ruff`, `mypy`), and Criterion micro-benchmarks in [`crates/cctag-core/benches/pipeline.rs`](https://github.com/Norman-Francois/cctag-rs/blob/master/crates/cctag-core/benches/pipeline.rs) (`256×256` and multi-marker `1080p` 3-crown, `localize_only`, and 4-crown scenes):

```bash
just bench-generate quick bench_datasets/quick
just bench sweeps bench_results/sweeps
just bench-test
just bench-core   # or: cargo bench -p cctag-core --bench pipeline
```
