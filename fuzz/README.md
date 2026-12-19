# Fuzzing `cctag-core`

This directory contains a standalone `cargo-fuzz` harness (excluded from the
root Cargo workspace) to verify that `cctag-core` never panics on untrusted
image buffers or configuration JSON.

## Targets

- `detect_raw`: fuzzes `color_buffer_to_gray` and `detect_raw_gray` with
  bounded dimensions (`<= 256x256`), varied strides (including invalid
  strides), channel counts, BGR/RGB order, crown counts, and identification mode.
- `params_json`: fuzzes `serde_json::from_slice::<Params>(data)` followed by
  `Params::validate()` (and JSON re-serialization for valid configs).

## Prerequisites

`cargo-fuzz` requires a nightly Rust toolchain on Linux or macOS:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
```

## Running

From the repository root:

```bash
# Run the raw buffer detector fuzzer
cargo +nightly fuzz run detect_raw

# Run the JSON parameter parser fuzzer
cargo +nightly fuzz run params_json

# Run for a fixed time budget (e.g. 60 seconds)
cargo +nightly fuzz run detect_raw -- -max_total_time=60
```

If a crash is found, `cargo-fuzz` saves the reproducing input under
`fuzz/artifacts/<target>/`. Reproduce it with:

```bash
cargo +nightly fuzz run detect_raw fuzz/artifacts/detect_raw/<crash-file>
```
