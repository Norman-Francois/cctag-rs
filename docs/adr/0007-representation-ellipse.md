# ADR-0007 — Ellipse representation and invariants

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

The C++ represents an ellipse simultaneously by its 3×3 conic matrix and by its
geometric parameters (center, semi-axes, angle), with conversions in both
directions (`Ellipse.hpp`, `EllipseFromPoints.hpp`). The point is a `Point2d<Eigen::Vector3f>`
(x, y, w) while the code only handles affine points (w = 1). These redundancies
are a source of silent inconsistencies.

## Decision

- `Point2 { x: f32, y: f32 }`: no homogeneous component in the public type.
- `Ellipse` stores **center, semi-axes `a ≥ b`, angle** as the source of truth; the
  3×3 conic is a derived accessor, computed on demand.
- The constructor guarantees the invariants: `a ≥ b > 0`, angle in `(-π/2, π/2]`.
- 3×3 matrices (homographies) remain `nalgebra::Matrix3<f32>` but are
  confined to the `geom` module (DLT, projection).

## Consequences

- Positive: a single consistent representation, fewer conversion bugs.
- Positive: simple analytical tests (point/ellipse distance, perimeter, intersections).
- Negative: the conic is recomputed on every call — cached if profiling
  justifies it (criterion bench S4).

## Rejected alternatives

- **Conic as the source of truth**: more compact, but the invariants (real ellipse,
  sign, degeneracy) are harder to guarantee.
- **Keeping Vector3f everywhere**: source compatibility with the C++, but wastes
  memory and complicates the bindings.
