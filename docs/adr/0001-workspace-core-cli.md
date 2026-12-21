# ADR-0001 — `core` + `cli` workspace, flat public API

- **Status**: Accepted
- **Date**: 2026-12-17

> **Update (2026-12-20)** — the "future bindings" have shipped as the `cctag-c` (C FFI), `cctag-py` (PyO3) and `cctag-wasm` crates, all **outside the workspace** (see ADR-0038). There is no `cctag-ffi` crate and no R binding. The workspace contains `cctag-core` and `cctag-cli`.

## Context

The port must eventually serve as a library for Python and R bindings, while
offering a command-line tool from day one. The original C++ mixes library
(`src/cctag`) and application code (`application/detection/main.cpp`) and exposes a C++ API
with pointers, iterators and internal types (Eigen).

## Decision

Create a Cargo workspace with two crates:

- `cctag-core`: library only, no binary, no dependency on the CLI;
- `cctag-cli`: thin binary (clap + image I/O + serialization).

The public API of `cctag-core` is limited to owned data structs and slices:
no generics, no trait objects, no explicit lifetimes in public
signatures. Internal types (indexed collections, conics, intermediate states)
remain `pub(crate)`.

## Consequences

- Positive: natural FFI boundary — a future `cctag-ffi` crate can convert
  `DetectedMarker` into C structs and then into Python/R objects without touching the algorithm.
- Positive: the CLI does not pollute the library (no `clap` in the core).
- Negative: a few copy allocations at the boundaries (acceptable, see ADR-0010).

## Rejected alternatives

- **Single crate with a `cli` feature**: simpler but mixes responsibilities and makes the
  API less clear for bindings.
- **Exposing the internal API as is**: Fortran-like, but makes the Python/R bindings
  very costly to write.
