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
