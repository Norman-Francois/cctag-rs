> **Note**: English reference documentation (last synchronized: 2026-12-20).

# Oracle and Metrics (Phases 0 and 7)

The reference C++ implementation (`alicevision/CCTag`, commit `76f79a21d40cb311842947777b6dc59d3a9cc759`)
serves **solely as a development oracle**. It is neither a dependency nor a component of the workspace (ADR-0012).

## 1. Final Comparison (`scripts/compare.py`)

```bash
# C++ oracle (./detection binary or oracle harness)
./detection -n 3 -i /path/to/image.png > /tmp/oracle.txt

# Rust port
cargo run --release -p cctag-cli -- \
  -n 3 -i /path/to/image.png --json > /tmp/rust.json

python3 scripts/compare.py /tmp/oracle.txt /tmp/rust.json --tolerance 1.0
```

The C++ output contains lines `x y id status`; `status == 1` means `id_reliable`,
and `id` is **0-based** (`0..31` / `0..127`), aligned with `DetectedMarker::id` (ADR-0033).

## 2. Step-by-Step S1–S7 Comparison (`scripts/compare_stages.py`)

When OpenCV/Eigen are not installed, the standalone harness `/tmp/cctag_oracle/oracle.cpp`
(compiled with `g++ -O2 -std=c++17`) reproduces S1–S7 from the C++ source code and compares
each stage against `cargo build --release --example dump_stages -p cctag-core`:

```bash
cargo build --release --example dump_stages -p cctag-core
python3 scripts/compare_stages.py fixtures/golden/01.png fixtures/golden/02.png
```

## 3. Validation Set and Measured Results

- `fixtures/golden/01.png`: 5 reliable markers (IDs `0, 15, 16, 19, 20`) —
  S1/S2/S3 `1.0000`, precision `1.0000`, recall `1.0000`, max center error `0.35 px`.
- `fixtures/golden/02.png`: 6 reliable markers (IDs `6, 11, 16, 17, 22, 25`) —
  S1/S2/S3 `1.0000`, precision `1.0000`, recall `1.0000`, max center error `0.38 px`
  (includes the intentional `-0.5 px` offset at `L=0` documented in [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)).
- Synthetic markers generated in `crates/cctag-core/tests/synthetic.rs` (`r_i = r_outer / ratio` and `8×8` supersampled targets).
