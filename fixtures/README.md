# Fixtures

- `sample.png`: legacy synthetic 3-crown marker used as a smoke test. Exact synthetic
  test images are generated dynamically in `crates/cctag-core/tests/synthetic.rs`
  using the `r_i = r_outer / ratio` convention (0-based IDs `0..31`).

Usage:

```bash
cargo run -p cctag-cli -- -i fixtures/sample.png --json
```

- `golden/01.png` and `golden/02.png`: official real images from the upstream `alicevision/CCTag` test dataset, versioned in the repository (ADR-0027) and verified by `crates/cctag-core/tests/golden_images.rs`. The C++ oracle itself remains outside the workspace (ADR-0012).
