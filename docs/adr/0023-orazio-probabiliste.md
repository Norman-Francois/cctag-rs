# ADR-0023 — Probabilistic identification decision

- **Status**: Superseded by [ADR-0029](0029-identification-exacte.md)
- **Date**: 2026-12-18

## Context

Our previous decision used ad-hoc thresholds (`score < 3`, normalized cost
`< 0.25`, 3/4 majority) and produced false IDs on the earth texture. CCTag
computes a probability `exp(-Orazio distance)` per cut and per ID, keeps the
winning ID for each cut, then averages the probabilities of the ID that won the
most cuts; the ID is reliable if this average exceeds `minIdentProba = 1e-6`.

## Decision

- Replace the ad-hoc thresholds with CCTag's probabilistic decision.
- Normalize the Orazio distance by the number of samples before the
  exponential: the raw sum over 100 samples caused systematic floating-point
  underflow (`exp(-180) ≈ 0`).
- Use the normalized residual from ADR-0022 as a secondary check
  (`<= 2.7`).

## Consequences

- Positive: output consistent with the C++ tool (no more `id=Some` on the
  earth texture).
- Negative: the normalization is not bit-for-bit identical to the C++; to be
  reassessed once the official golden tests are available.
