## Summary
Describe what this PR changes and why.

## Checklist
- [ ] `cargo test --workspace` (or `just test-all`) passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo fmt --all -- --check` passes
- [ ] Python tests/linters (`pytest`, `ruff`, `mypy`) pass (if `crates/cctag-py` is touched)
- [ ] `cctag-c` tests & `cbindgen` header sync check pass (if `crates/cctag-c` is touched)
- [ ] `cctag-wasm` check/tests pass (if `crates/cctag-wasm` is touched)
- [ ] `mkdocs build --strict` and `cargo doc` pass (if docs are touched)
- [ ] Determinism and accuracy are preserved
