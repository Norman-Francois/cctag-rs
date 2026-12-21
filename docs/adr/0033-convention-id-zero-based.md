# ADR-0033 — 0-based identifier convention for `DetectedMarker::id`

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

In `alicevision/CCTag`, two conventions coexist:
- `CCTag::id()` (`Identification.cpp:1430`), the outputs of the `./detection` binary (`x y id status`), the regression suite (`Regression.cpp`) and the printable files (`markersToPrint/0000.pdf..0031.pdf`) use **0-based** identifiers (`0..31` for 3 rings, `0..127` for 4 rings);
- `CCTagMarkersBank::identify()` (`CCTagMarkersBank.cpp:116`) returns `imin + 1` (**1-based**).

In `cctag-core`, `DetectedMarker::id` returned `Some(index + 1)` (1-based), creating a systematic `+1` offset relative to `CCTag::id()` and `scripts/compare.py`.

## Decision

- Align `DetectedMarker::id` with the **0-based** convention (`Some(index)`) of `CCTag::id()` and `./detection`.
- Keep `MarkerBank::identify()` **1-based** (`Ok(index + 1)`), faithful to `CCTagMarkersBank::identify()`.

## Consequences

- Positive: direct comparison without conversion between `cctag-cli --json`, `./detection` and `scripts/compare.py`; consistency with `markersToPrint/0000..0031`.
- Negative: change of convention (+1 -> 0-based) on `DetectedMarker::id` for existing Rust callers.
