# ADR-0022 — Center optimization by grid search (no LM)

- **Status**: Accepted — corrects the "exact LM" decision of the plan
- **Date**: 2026-12-18

## Context

The initial plan called for an exact Levenberg-Marquardt for
`refineConicFamilyGlob`, based on the parameter `_useLMDif = true`. Analysis of
the CCTag sources shows that this parameter and the declaration
`refineConicFamily(..., bool useLmDif)` are **vestigial**: no LM implementation
exists in the active code. The CPU path uses a coarse-to-fine grid search
(`imageCenterOptimizationGlob`) in an ellipse-conditioned space, halving
`neighbourSize` until it reaches 0.02 px.

## Decision

- Implement CCTag's actual grid search, not an LM.
- Use the `costFunctionGlob` cost (squared differences between pairs of
  rectified cuts).
- Stop when `neighbourSize × max(a,b) <= 0.02` px.
- Final residual normalized by the amplitude of the median barcode;
  failure if `residual > 2.7`, quality = `1 / residual`.

## Consequences

- Positive: fidelity to the actual behavior of the C++ tool.
- Positive: no additional optimization dependency.
- Negative: the `_useLMDif` parameter remains exposed for compatibility but has
  no effect, as in the C++.
