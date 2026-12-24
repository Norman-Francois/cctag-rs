# `cctag-rs` Documentation

This directory holds the project documentation and visual assets for **`cctag-rs`**.

## Where to Find What

| Path / URL | Format | Purpose |
| :--- | :--- | :--- |
| [norman-francois.github.io/cctag-rs](https://norman-francois.github.io/cctag-rs/) | MkDocs Material (GitHub Pages) | Main documentation portal: tutorials, how-to guides, CLI, C, WASM, **Python API reference**, glossary, compatibility, architecture, and algorithm internals |
| [docs.rs/cctag-core](https://docs.rs/cctag-core) | `rustdoc` (`docs.rs`) | Canonical **Rust API reference** generated directly from `///` doc comments in `crates/cctag-core` (with doc-tests) |
| [Live WASM Demo](https://norman-francois.github.io/cctag-rs/demo/) | WebAssembly (`cctag-wasm`) | Zero-install interactive browser detector powered by `web/` |
| [`en/`](en/) | Markdown (`docs_dir` in `mkdocs.yml`) | Single source of truth for all published narrative guides and the `mkdocstrings` Python API page |
| [`adr/`](adr/README.md) | Markdown (42 records) | Architecture Decision Records (`0001`–`0042`) documenting every major design trade-off |
| [`assets/`](assets/) | PNG / SVG | Visual assets shared across `README.md` and the MkDocs site |
| `requirements.txt` | pip requirements | Pinned documentation build dependencies shared between local builds and CI |

## Single Source of Truth

Each documentation format serves its native ecosystem:

- **Python API reference** is generated automatically from docstrings in `crates/cctag-py/python/cctag/*.py` and `crates/cctag-py/python/cctag/_cctag.pyi` via **`mkdocstrings[python]`** (`docstring_style: numpy`, `allow_inspection: false`). Mirror docstrings in `crates/cctag-py/src/*.rs` so runtime `help()` stays accurate.
- **Rust API reference** lives in `crates/cctag-core` `///` doc comments (`docs.rs` / `cargo doc --all-features`). `crates/cctag-core/src/guides.rs` only links back to this MkDocs portal to avoid duplication.
- **Narrative docs, CLI, photogrammetry, glossary, compatibility, and algorithm explanations** live strictly in [`en/`](en/) following the [Diátaxis](https://diataxis.fr/) structure (`tutorials/`, `guides/`, `reference/`, `explanation/`).

## Build Locally

```bash
# Install the exact CI documentation stack
python3 -m pip install -r docs/requirements.txt

# Build and verify the MkDocs site (strict mode fails on broken links/anchors)
mkdocs build --strict

# Live-reload preview at http://127.0.0.1:8000
mkdocs serve

# Build and open the Rust API reference locally (strict missing_docs check)
RUSTDOCFLAGS="-D warnings -W missing_docs" cargo doc -p cctag-core --all-features --no-deps --open
```

If you have [`just`](https://github.com/casey/just) installed, run `just docs` to execute both checks.

## Documentation Language Policy

All published documentation, docstrings, ADRs, and code comments for public APIs are written in **English** to match the repository and keep maintenance unified.
