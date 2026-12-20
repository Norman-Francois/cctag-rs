# Architecture Decision Records (ADRs)

All major design choices in **`cctag-rs`** are documented as numbered Architecture Decision Records in [`docs/adr/`](https://github.com/Norman-Francois/cctag-rs/tree/master/docs/adr) on GitHub (written in French).

- **Index:** [docs/adr/README.md](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/README.md) — **39** ADRs covering workspace layout, pure-Rust dependencies, numerical precision, determinism, S1–S7 parity fixes, Rayon parallelism, Python bindings, and validation.

## Key Decisions

- **Workspace & pure Rust:** [ADR-0001](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0001-workspace-core-cli.md), [ADR-0002](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0002-pure-rust-deps.md)
- **Determinism & numeric precision:** [ADR-0003](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0003-compatibilite-f32.md), [ADR-0005](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0005-determinisme.md), [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)
- **Pipeline parity (S1–S7):** [ADR-0014](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0014-canny-exact.md), [ADR-0016](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0016-vote-exact.md), [ADR-0019](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0019-homographie-exacte.md), [ADR-0029](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0029-identification-exacte.md), [ADR-0039](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0039-correctifs-parite-algorithme-et-validation.md)
- **Parallelism & APIs:** [ADR-0036](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0036-parallelisme-cpu-rayon.md), [ADR-0037](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0037-ergonomie-api-generateur-overlay.md), [ADR-0038](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0038-binding-python-pyo3.md)

## French Documentation

Additional reference guides in French are archived in [`docs/fr/`](https://github.com/Norman-Francois/cctag-rs/tree/master/docs/fr).
