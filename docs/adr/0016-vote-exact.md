# ADR-0016 — Faithful voting (supersedes the ADR-0013 approximation)

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

ADR-0013 accepted both gradient polarities during voting to compensate for an
approximate Canny. With the exact Canny from ADR-0014, the 9x9 gradients follow
the same convention as C++: consecutive rings have opposite gradients. The
relaxation was masking false candidates.

## Decision

- Port `gradientDirectionDescent` exactly: Bresenham walk (`updateXY`), first
  two steps before coherence check, gradient inversion via `sign(g·g_ref)`,
  neighbor search along the dominant axis.
- Restore the strict test `-dot(g1, g2) >= angleVoting` (0 by default).
- Keep the deterministic seed order (ADR-0005).

## Consequences

- Positive: `before`/`after` match the C++ links, making
  `addCandidateFlowtoCCTag` possible.
- Negative: the voting chain rejects markers whose polarity does not follow the
  CCTag convention; this is the reference behavior.
