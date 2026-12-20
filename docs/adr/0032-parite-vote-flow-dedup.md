# ADR-0032 — Exact parity of voting, flow components, assembly and deduplication

- **Status**: Accepted — supersedes ADR-0018 and ADR-0028 on residual discrepancies
- **Date**: 2026-12-18

## Context

The step-by-step comparison against `alicevision/CCTag` revealed several critical divergences in S1–S7:
- **S1**: `downsample_2` did not handle odd dimensions like `cv::resize(..., INTER_LINEAR)`.
- **S3 (`Bresenham.cpp` / `Vote.cpp`)**: `field_descent` wrongly stopped the descent when `dx² + dy² <= thrGradientMagInVote`, tested the map from the 1st step, `vote` did not reset `chosen = None` at each ring (accepting partial chains) and duplicated the `seeds` on each additional vote.
- **S4/S5 (`Vote.cpp`, `EllipseGrowing.cpp`, `Detection.cpp`)**: convex linking shared a global `processed` instead of a local `processed` + deferred `processed_in`; `add_candidate_flow_to_cctag` iterated over `outer_points` instead of `filtered`, used `polar_distance` instead of `is_in_ellipse` and a nonexistent `strict = false` fallback; quality used the Ramanujan perimeter instead of `rasterizeEllipsePerimeter`; assembly took the first candidate found instead of the max score.
- **S6/S7 (`Multiresolution.cpp`, `Detection.cpp`, `Identification.cpp`)**: `Vec::dedup_by` only compared adjacent elements and `markers_overlap` used the minor axis `b` instead of the major axis (`a` in Rust = `b()` in C++); `PreparedMarker` replaced the real Canny gradient with the analytic normal and forced `scale = 1.0`.

## Decision

Fully align S1–S7 with the reference C++ code:
- `downsample_2` faithful to `cv::resize` `INTER_LINEAR`;
- `field_descent`, `vote`, `edge_linking`, `ellipse_growing`, `add_candidate_flow_to_cctag` (strict rejection, no `strict = false` fallback), `rasterize_perimeter`, `flowComponentAssembling` (max score) and the `+0.5` offset of `outer_ellipse` faithful to the C++;
- deduplication by two `update_markers` passes with `markers_equal` (`isEqual`, radius `0.5 * major_axis`) and preservation of the real Canny gradients (`OuterPoint`) as well as `scale = 2^level` and `initial_center`.

## Consequences

- Positive: 100% match on S1–S3, same S5 candidates per level, and 100% recall/precision (error < 0.35 px) on the official fixtures `01.png` and `02.png`.
- Negative: the historical synthetic tests that exploited the partial-chain bug or an inverted radius had to be fixed.
