# 0002. Bound listings at the API; snapshot-guard the contract

- **Status**: Accepted
- **Date**: 2026-07-23
- **Area**: helm-api / P2 boundary
- **Related**: openspec/changes/archive/2026-07-23-phase-0-bedrock/, ADR-0001

## Context

Frontends must not pull unbounded listings over IPC (P1∩P2). The public API surface also must not drift silently across crates and future UI consumers.

## Decision

Expose directory listing only as `Query::ListWindow { path, offset, len } → WindowResult { rows, total }` with `rows.len() ≤ len`. Guard the public API with a committed **schemars JSON Schema + insta** snapshot so shape changes fail CI until explicitly updated.

## Alternatives considered

- **Unbounded list query** — rejected: puts IPC on the hot path
- **Prose/docs-only API contract** — rejected: silent drift
- **Chosen — bounded window + schema snap** — structural bound + mechanical guard

## Consequences

### Positive
- Hot path stays in core; CLI/desktop/tui share one contract
- Breaking API edits are intentional and reviewable

### Negative
- Every additive API field requires a snapshot update in the same change

### Neutral
- `Command` / `Event` enums are seeded now and grow additively

## References

- Archive: `openspec/changes/archive/2026-07-23-phase-0-bedrock/`
- Specs: `openspec/specs/frontend-api/`, `openspec/specs/listing-engine/`
