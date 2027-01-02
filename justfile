# Common developer tasks for cctag-rs (https://github.com/casey/just)

default:
    @just --list

# Run formatting, clippy, version sync, and workspace tests
check: versions
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace --all-features

# Test workspace plus standalone crates (cctag-c, cctag-wasm)
test-all: versions
    cargo test --workspace --all-features
    cargo test -p cctag-core --no-default-features
    cargo test --manifest-path crates/cctag-c/Cargo.toml
    cargo check --manifest-path crates/cctag-wasm/Cargo.toml

# Verify standalone crate versions match workspace.package.version
versions:
    python3 scripts/check_versions.py

# Validate docs parity, build Rust API docs (strict missing_docs), and build MkDocs site
docs:
    python3 scripts/check_docs.py
    RUSTDOCFLAGS="-D warnings -W missing_docs" cargo doc -p cctag-core --all-features --no-deps
    mkdocs build --strict

# Run a short cargo-fuzz smoke session (requires nightly + cargo-fuzz)
fuzz seconds="30":
    cargo +nightly fuzz run detect_raw -- -max_total_time={{seconds}}
    cargo +nightly fuzz run params_json -- -max_total_time={{seconds}}

# Generate synthetic benchmark dataset (suite: quick, standard, sweeps, stress, scaling, all)
bench-generate suite="quick" out="bench_results/dataset":
    python3 scripts/bench/generate_dataset.py --suite {{suite}} --out {{out}}

# Run benchmark harness on a synthetic suite or custom folder
bench suite="quick" out="bench_results/latest":
    cargo build --release -p cctag-cli
    python3 scripts/bench/benchmark.py --suite {{suite}} --save-diffs --out-dir {{out}}

# Test Python benchmark scripts (pytest + ruff + mypy)
bench-test:
    pytest scripts/bench/tests
    ruff check --config crates/cctag-py/pyproject.toml scripts/bench
    mypy --config-file crates/cctag-py/pyproject.toml scripts/bench

# Run Criterion macro-benchmarks for cctag-core
bench-core:
    cargo bench -p cctag-core --bench pipeline
