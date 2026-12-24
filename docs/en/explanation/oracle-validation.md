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

| Dataset | Ground Truth | Measured Result |
| :--- | :--- | :--- |
| `fixtures/golden/01.png` (`1920×1440`) | 5 reliable markers (IDs `0, 15, 16, 19, 20`, incl. edge-clipped `#16`) | S1–S3 parity `1.0000`, precision `1.0000`, recall `1.0000`, max center delta `0.35 px` |
| `fixtures/golden/02.png` (`1920×1440`) | 6 reliable markers (IDs `6, 11, 16, 17, 22, 25`) | S1–S3 parity `1.0000`, precision `1.0000`, recall `1.0000`, max center delta `0.38 px` *(includes intentional ADR-0035 `-0.5 px` L=0 fix)* |
| `crates/cctag-core/tests/synthetic.rs` | `8×8` supersampled targets (`r_i = r_outer / ratio`) | `3/3` detected (`L=0` & multi-level): center error `0.021 px` (tilted ellipse), `0.054 px` (circle), `0.131 px` (off-center circle) |

Run the automated test suites directly:

```bash
cargo test --workspace --all-features
cargo test -p cctag-core --no-default-features
```
