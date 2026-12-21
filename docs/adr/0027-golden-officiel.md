# ADR-0027 — Versioned official fixtures

- **Status**: Accepted
- **Date**: 2026-12-18

> **Update (2026-12-20)** — the C++ oracle outputs are now used: 11/11 parity on `01.png`/`02.png` (ADR-0032, 0034, 0039). `golden_images.rs` remains free of any C++ dependency.

## Context

The benchmark of ADR-0015 could not be used for lack of images and reference
outputs.

## Decision

- Version `fixtures/golden/01.png` and `02.png`, extracted from commit
  `76f79a21d40cb311842947777b6dc59d3a9cc759` of the CCTag repository.
- Add tests that run the pipeline on these images and check geometry
  finiteness and determinism.
- The C++ outputs (`x y id status`) must be generated separately and placed
  alongside for the `scripts/compare.py` script; they are not provided yet.

## Consequences

- Positive: non-regression on the reference scenes.
- Negative: quantified 99.9% calibration still depends on the C++ oracle.
