# Fixtures

- `sample.png`: legacy synthetic 3-crown marker used as a smoke test. Exact synthetic
  test images are generated dynamically in `crates/cctag-core/tests/synthetic.rs`
  using the `r_i = r_outer / ratio` convention (0-based IDs `0..31`).

Usage:

```bash
cargo run -p cctag-cli -- -i fixtures/sample.png --json
```

Real images from the upstream CCTag project (`sample/01.png`, etc.) can be placed
here for golden tests; the C++ oracle itself remains outside the workspace
(ADR-0012).
