# Oracle Validation

The reference C++ implementation ([`alicevision/CCTag`](https://github.com/alicevision/CCTag), commit `76f79a21d40cb311842947777b6dc59d3a9cc759`) serves **solely as a development oracle**. It is neither a dependency nor a component of the workspace ([ADR-0012](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0012-strategie-tests.md)).

---

## 1. End-to-End Comparison (`scripts/compare.py`)

Compare the C++ `./detection` output against `cctag-cli`:

```bash
# C++ oracle (./detection binary or oracle harness)
./detection -n 3 -i /path/to/image.png > /tmp/oracle.txt

# Rust port
cargo run --release -p cctag-cli -- \
  detect -n 3 -i /path/to/image.png --json > /tmp/rust.json

python3 scripts/compare.py /tmp/oracle.txt /tmp/rust.json --tolerance 1.0
```

Each C++ line contains `x y id status` (`status == 1` means `id_reliable`, and `id` is **0-based**, matching `DetectedMarker::id` per [ADR-0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md)).

---

## 2. Stage-by-Stage S1–S7 Comparison (`scripts/compare_stages.py`)

When OpenCV/Eigen are unavailable, a standalone C++17 oracle harness (built outside the repository, e.g., `/tmp/cctag_oracle/oracle.cpp` compiled with `g++ -O2 -std=c++17`) reproduces S1–S7 from the upstream source and compares every stage against `cctag-core`'s `dump_stages` example:

```bash
cargo build --release --features internals --example dump_stages -p cctag-core
python3 scripts/compare_stages.py fixtures/golden/01.png fixtures/golden/02.png
```

---

## 3. Validation Datasets & Measured Results

| Dataset | Reference / Ground Truth | Measured Result |
| :--- | :--- | :--- |
| `fixtures/golden/01.png` (`1920×1440`) | 5 reliable markers (IDs `0, 15, 16, 19, 20`, incl. edge-clipped `#16`) | `5/5` (`prec=1.0000`, `rec=1.0000`). Median center Δ vs C++: `0.206 px`; edge-clipped `#16` varies `0.04–1.27 px` across C++ TBB runs |
| `fixtures/golden/02.png` (`1920×1440`) | 6 reliable markers (IDs `6, 11, 16, 17, 22, 25`) | `6/6` (`prec=1.0000`, `rec=1.0000`), median center Δ `0.186 px`, max `0.37 px` *(incl. intentional ADR-0035 L=0 fix)* |
| `crates/cctag-core/tests/synthetic.rs` | `8×8` supersampled targets (`r_i = r_outer / ratio`) | `3/3` detected (`L=0` & multi-level): center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center circle) |
| Synthetic 3-crown sweeps (`66` images, `264` GT) | Multi-axis sweeps via [`benchmark.py`](../guides/benchmarking.md) vs C++ `76f79a2` | `cctag-rs`: **`209 TP, 0 FP`**, GT median **`0.0920 px`** (`L=0`: `0.0719 px`), `10.00×` faster & `66.1` vs `135.4 MB` RSS · C++: `211 TP, 1 FP`, GT median `0.2266 px` |

*(Note: vs. full compiled `alicevision/CCTag` with OpenCV + TBB, S1–S3 differ slightly on `L > 0` (`cv::resize` fixed-point rounding), on `1 px` image borders (`canny::thin` vs `thinning.cpp`), and on S3 field links where Rust fixes the `Bresenham.cpp` origin-gradient bug; upstream C++ outputs are also non-deterministic across runs under TBB/`thread_local pcg32`.)*

Run the automated test suites directly:

```bash
cargo test --workspace --all-features
cargo test -p cctag-core --no-default-features
```

For end-user A/B benchmarking against `./detection` on custom photo sets or challenging synthetic sweeps (`report.html`, CSV/JSON/Markdown exports, visual diffs, and Docker setup), see **[Benchmarking & Comparing with `alicevision/CCTag`](../guides/benchmarking.md)**.
