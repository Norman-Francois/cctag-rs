# ADR-0004 — Explicit configuration instead of global singletons

- **Status**: Accepted
- **Date**: 2026-12-17

## Context

The original C++ uses several pieces of global state: `CCTagVisualDebug::instance()`,
`CCTagFileDebug::instance()`, `Parameters::OverrideLoaded/Override` (parameters
overriding those passed as arguments) and `std::srand(1)`. These singletons make
tests non-isolated and behavior dependent on execution order.

## Decision

- `Params` is an owned struct, built explicitly and passed by reference to `detect`.
  No global override: what the caller passes is what is used.
- Debug/visualization is an optional CLI module, never a core singleton.
- No global randomness in the core.

## Consequences

- Positive: two calls with the same parameters give the same result, regardless of
  the process state.
- Positive: parallel tests are safe.
- Negative: applications that relied on the global override will have to pass
  their parameters explicitly (simple migration).

## Rejected alternatives

- **Keeping `Parameters::Override`**: faithful, but a dangerous anti-pattern for a
  library.
- **Thread-local**: better for compatibility but still invisible in the
  signature, hence hard to test.
