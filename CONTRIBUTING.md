# Contributing to CCTag Rust

Thank you for your interest in contributing to **CCTag Rust**!

## Repository Structure

- `crates/cctag-core`: Pure-Rust detection, identification, bank, generator, and overlay library.
- `crates/cctag-cli`: Command-line interface (`cctag`).
- `crates/cctag-py`: Python bindings (`cctag-rs`, PyO3 + NumPy + maturin).
- `docs/`: Technical documentation, Architecture Decision Records (ADRs), and guides.
- `fixtures/`: Official CCTag test images and golden samples.

## Development Setup

### Rust (`cctag-core` & `cctag-cli`)

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo doc -p cctag-core --all-features --no-deps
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

## Guidelines

1. **Preserve determinism and precision**: Any change to `cctag-core` must keep bit-for-bit determinism across `-j 1`, multi-threaded (`-j N`), and batch execution, and must pass all golden and synthetic accuracy tests.
2. **Code quality**: Keep functions focused, avoid unsafe code, and run `cargo fmt`, `cargo clippy`, `ruff`, and `mypy` before submitting a PR.
3. **Tests**: Add unit or integration tests for new features or bug fixes.
4. **License**: By contributing, you agree that your contributions will be licensed under the **MPL-2.0** license.
