# Architecture Decision Records (ADRs)

All major design choices in **`cctag-rs`** are documented as numbered Architecture Decision Records in [`docs/adr/`](https://github.com/Norman-Francois/cctag-rs/tree/master/docs/adr) on GitHub (full table: [docs/adr/README.md](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/README.md)).

Below is a thematic index of all **42** ADRs.

---

## 1. Workspace, Dependencies & API Design

| ADR | Title | Status |
| :--- | :--- | :---: |
| [0001](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0001-workspace-core-cli.md) | `core` + `cli` workspace, flat public API | Accepted |
| [0002](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0002-pure-rust-deps.md) | 100% Rust dependencies, no native OpenCV | Accepted |
| [0004](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0004-configuration-explicite.md) | Explicit configuration instead of global singletons | Accepted |
| [0007](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0007-representation-ellipse.md) | Ellipse representation and invariants (`a >= b > 0`) | Accepted |
| [0008](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0008-heuristiques-isolees.md) | Isolated and named historical heuristics | Accepted |
| [0009](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0009-erreurs-typees.md) | Typed errors instead of exceptions and error codes | Accepted |
| [0010](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0010-collection-indexee.md) | Indexed point collection instead of raw pointers | Accepted |
| [0011](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0011-pas-de-gpu-v1.md) | No GPU in v1, decoupled architecture | Accepted |
| [0024](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0024-cli-reliable-only.md) | Reliable-only CLI by default | Accepted |
| [0037](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0037-ergonomie-api-generateur-overlay.md) | API ergonomics, raw inputs, SVG/PNG generator, CSV, and `overlay` feature | Accepted |
| [0038](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0038-binding-python-pyo3.md) | Python bindings `cctag` via PyO3, `rust-numpy`, and Maturin (`abi3`) | Accepted |

## 2. Numerical Precision, Determinism & Coordinate Conventions

| ADR | Title | Status |
| :--- | :--- | :---: |
| [0003](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0003-compatibilite-f32.md) | Exact bank compatibility and `f32` arithmetic | Accepted |
| [0005](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0005-determinisme.md) | Determinism: local RNG and stable ordering | Accepted |
| [0030](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0030-conique-normalisee.md) | Full conic normalization in `Ellipse::from_conic` | Accepted |
| [0033](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0033-convention-id-zero-based.md) | 0-based identifier convention for `DetectedMarker::id` | Accepted |
| [0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md) | Consistent pixel origin at level 0 (removing `+0.5` at `L=0`) | Accepted |

## 3. Pipeline Parity (S1–S7)

| ADR | Title | Status |
| :--- | :--- | :---: |
| [0006](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0006-canny-imageproc.md) | Canny recomposed from `imageproc` primitives | Superseded (0014) |
| [0013](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0013-ecarts-assumes.md) | Deliberate deviations (fitting, identification, polarity) | Superseded |
| [0014](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0014-canny-exact.md) | Exact `9×9` Canny (supersedes 0006) | Accepted |
| [0016](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0016-vote-exact.md) | Faithful voting (supersedes approximation 0013) | Accepted |
| [0017](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0017-lmeds-deterministe.md) | Deterministic LMeDs for outliers | Accepted |
| [0018](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0018-circle-growing-fallback.md) | Circle-growing fallback | Superseded (0032) |
| [0019](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0019-homographie-exacte.md) | Exact homography for cuts | Accepted |
| [0020](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0020-dedup-isoident.md) | Deduplication by overlap | Accepted |
| [0021](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0021-edge-points-no-truncation.md) | No truncation of edge points | Accepted |
| [0022](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0022-grid-search-no-lm.md) | Real CCTag grid, no LM | Accepted |
| [0023](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0023-orazio-probabiliste.md) | Probabilistic Orazio decision | Superseded (0029) |
| [0025](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0025-ellipse-growing-strict.md) | Strict ellipse growing | Accepted |
| [0026](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0026-assembly-strict.md) | Strict assembly and rings | Accepted |
| [0028](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0028-strict-first-ring-fallback.md) | Strict rings then numeric fallback | Superseded (0032) |
| [0029](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0029-identification-exacte.md) | Exact identification (supersedes 0023) | Accepted |
| [0031](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0031-fitzgibbon-et-pcg32.md) | Direct Fitzgibbon fitting and local `Pcg32` PRNG | Accepted |
| [0032](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0032-parite-vote-flow-dedup.md) | Exact parity for voting, flow components, assembly, and deduplication | Accepted |
| [0039](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0039-correctifs-parite-algorithme-et-validation.md) | S2–S7 algorithmic parity fixes and validation hardening | Accepted |

## 4. Parallelism, Performance, Memory & Validation Strategy

| ADR | Title | Status |
| :--- | :--- | :---: |
| [0012](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0012-strategie-tests.md) | Synthetic tests + C++ oracle outside production | Accepted |
| [0015](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0015-oracle-harness.md) | Oracle-driven comparison harness | Accepted |
| [0027](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0027-golden-officiel.md) | Versioned official fixtures | Accepted |
| [0034](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0034-validation-etape-par-etape.md) | Standalone C++ oracle harness and step-by-step validation | Accepted |
| [0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md) | Deterministic CPU parallelism (`rayon`) and 24 MP memory control | Accepted |
| [0040](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0040-filtre-dog-separable-f32.md) | Strip-based rank-1 separable `9×9` DoG gradient in `f32` | Accepted |
| [0041](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0041-grid-search-lockstep-s7.md) | 25-point lock-step S7 grid search and `h_inv` hoisting | Accepted |
| [0042](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0042-profil-release-lto.md) | Release LTO and single codegen unit profiles | Accepted |
