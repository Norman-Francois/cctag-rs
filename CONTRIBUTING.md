# Contributing to cctag-rs

Thank you for your interest in contributing to **cctag-rs**!

## Repository Structure

- `crates/cctag-core`: Pure-Rust detection, identification, bank, generator, PDF, and overlay library.
- `crates/cctag-cli`: Command-line interface (`cctag`).
- `crates/cctag-py`: Python bindings (`cctag-rs`, PyO3 + NumPy + maturin, standalone crate).
- `crates/cctag-c`: C ABI bindings (`cdylib`/`staticlib`/`rlib`, `include/cctag.h`, standalone crate).
- `crates/cctag-wasm`: WebAssembly bindings (`wasm-bindgen`, standalone crate).
- `web/`: Interactive browser demo powered by `cctag-wasm`.
- `examples/`: Interactive quickstart Jupyter notebook (`quickstart.ipynb`).
- `fuzz/`: Standalone `cargo-fuzz` harness (`detect_raw`, `params_json`).
- `docs/`: Documentation portal source (`docs/en/`, Diátaxis layout), Architecture Decision Records (`docs/adr/`), visual assets (`docs/assets/`), and pinned build requirements (`docs/requirements.txt`). See [`docs/README.md`](docs/README.md).
- `docker/`: Optional reproducible benchmark container (`Dockerfile.benchmark`) and minimal C++ JSON oracle wrapper (`cctag_cpp_oracle.cpp`).
- `fixtures/`: Official CCTag test images and golden samples (`fixtures/golden/`).
- `scripts/`: Version/doc validation (`check_versions.py`, `check_docs.py`), oracle comparison scripts, and end-user A/B benchmark suite (`scripts/bench/`).

## Development Setup

If you have [`just`](https://github.com/casey/just) installed, common checks are available via `just check`, `just test-all`, `just versions`, `just docs`, `just bench`, `just bench-core`, and `just bench-test`.

### Rust (`cctag-core` & `cctag-cli`)

```bash
python3 scripts/check_versions.py
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p cctag-core --no-default-features
RUSTDOCFLAGS="-D warnings -W missing_docs" cargo doc -p cctag-core --all-features --no-deps
```

### Python (`cctag-py`)

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install maturin numpy pytest ruff mypy
maturin develop -m crates/cctag-py/Cargo.toml --release
pytest crates/cctag-py/tests
ruff check crates/cctag-py
mypy --config-file crates/cctag-py/pyproject.toml crates/cctag-py/python crates/cctag-py/tests
```

### C ABI (`cctag-c`)

```bash
cargo test --manifest-path crates/cctag-c/Cargo.toml
# Verify include/cctag.h matches src/lib.rs:
cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output /tmp/cctag_generated.h crates/cctag-c
diff -u crates/cctag-c/include/cctag.h /tmp/cctag_generated.h
```

### WebAssembly (`cctag-wasm`) & Docs

```bash
cargo test --manifest-path crates/cctag-wasm/Cargo.toml
wasm-pack build crates/cctag-wasm --target web --out-dir ../../web/pkg
python3 -m pip install -r docs/requirements.txt
mkdocs build --strict
```

### Benchmarking Suite (`scripts/bench/`)

```bash
pytest scripts/bench/tests
ruff check --config crates/cctag-py/pyproject.toml scripts/bench
mypy --config-file crates/cctag-py/pyproject.toml scripts/bench
cargo bench -p cctag-core --bench pipeline
```

## Guidelines

1. **Preserve determinism and precision**: Any change to `cctag-core` must keep bit-for-bit determinism across `-j 1`, multi-threaded (`-j N`), and batch execution, and must pass all golden and synthetic accuracy tests.
2. **Code quality**: Keep functions focused, avoid `unsafe` outside the minimal C FFI boundary in `cctag-c`, and run `cargo fmt`, `cargo clippy`, `ruff`, `mypy`, `cbindgen` (if touching `cctag-c`), and `mkdocs build --strict` + `RUSTDOCFLAGS="-D warnings -W missing_docs" cargo doc` (if touching docs or public APIs) before submitting a PR.
3. **Documentation sync**: Document public Python items in NumPy style inside `.py`, `_cctag.pyi`, and PyO3 `src/*.rs` (enforced by `crates/cctag-py/tests/test_docs.py`). Keep narrative docs in `docs/en/` rather than duplicating them inside `crates/cctag-core/src/guides.rs`.
4. **Tests**: Add unit or integration tests for new features or bug fixes.
5. **License**: By contributing, you agree that your contributions will be licensed under the **MPL-2.0** license.
