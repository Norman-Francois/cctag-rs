# ADR-0010 — Indexed point collection instead of raw pointers

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

The C++ `EdgePointCollection` is a 2D array of `EdgePoint*`, with pointer lists
manipulated in every stage (`std::list<EdgePoint*>`,
`std::vector<EdgePoint*>`). The code contains comments
`// TODO@stian: remove copying` and copies of whole vectors in loops.
This representation is prone to lifetime errors and bad for the cache.

## Decision

- Points are stored in a `Vec<EdgePoint>`; relations use
  `u32` indices (`EdgeId`) rather than references.
- The outputs of each stage are contiguous `Vec<EdgeId>` (or `SmallVec` if
  profiling justifies it), never linked lists.
- Stages borrow the collection via `&` / `&mut`; no raw pointers, no
  per-point allocation.

## Consequences

- Positive: guaranteed memory safety, clear ownership, better cache locality.
- Positive: candidates can be cloned by copying indices rather than whole
  structures.
- Negative: indirect access (`collection[id]`) — offset by the linearity of the buffers.

## Rejected alternatives

- **Rust references (`&EdgePoint`)**: elegant but makes mutable borrows
  impossible across stages (voting then linking).
- **`Arc<Mutex<…>>` per point**: prohibitive atomic cost for tens of thousands
  of points.
