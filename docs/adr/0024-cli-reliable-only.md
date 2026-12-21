# ADR-0024 — Reliable-only CLI output by default

- **Status**: Accepted
- **Date**: 2026-12-18

## Context

CCTag only considers markers whose status is `id_reliable` (`status == 1`) as
valid. Our CLI printed all candidates, including `Unidentified` ones detected
on textures, which gave the impression that the tool detected markers where
there were none.

## Decision

- By default, the CLI only outputs `DetectionStatus::Reliable` markers.
- The `--all` option prints all candidates for debugging.
- The core keeps returning all statuses: the display policy belongs to the
  CLI.

## Consequences

- Positive: behavior aligned with CCTag's `./detection`.
- Positive: interesting candidates remain accessible with `--all`.
