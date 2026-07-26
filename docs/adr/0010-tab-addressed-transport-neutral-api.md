# 0010. The frontend API is tab-addressed and transport-neutral

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-api / the P2 boundary
- **Related**: openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/, ADR-0002, ADR-0004

## Context

Phase 1's API addressed listings by **rendered path string**, an ambiguity its own dispatch code
documented as Phase 2's job to remove: two tabs on the same directory cannot be told apart. There
was no error type on the wire at all, and no way to know whether a listing was still streaming.
ADR-0004 commits to keeping a remote core possible, which makes "could this call cross a socket?"
a standing review question rather than a hypothetical.

## Decision

Address listings by **opaque `TabId`**, not by path. Carry `selected` on each `Row` and
`cursor_index` plus `complete` on `WindowResult`, so a frontend repaints — and knows whether to
expect more rows — from **one round trip**. Expose `Command::Execute { id, args }` over the
registry, a serde `ApiError` conveying what failed, on which target, why, and what now, and
queries for workspace structure, the command registry, the hotlist, and **chord resolution**.
Every event carries its originating pane and tab.

Hold the whole surface to **transport neutrality**: plain serializable data only — no handles,
pointers, shared memory, or same-process callbacks — and events stay **invalidation-shaped**, so a
consumer that misses one recovers by re-querying. State reachable *only* through the event stream
is forbidden.

## Alternatives considered

- **Keep path addressing** — rejected: cannot disambiguate two tabs on one directory, which is
  ordinary usage.
- **A data-carrying `Event::DirectorySize { size }`** for computed folder sizes — rejected: it
  would make a value reachable only by consuming an event, breaking recovery-by-re-query and the
  remote topology. The size instead lands in queryable state, with the event reduced to an
  invalidation.
- **Separate query types for workspace-scoped and workspace-free queries** — rejected: more honest
  by type, but it doubles the wire protocol and forces callers to pick a channel. An optional
  workspace parameter keeps one enum and makes "this query needs no workspace" a typed state.

## Consequences

### Positive
- A frontend with no in-process handle — a remote core, per ADR-0004 — can do everything the CLI
  can. That was **not** true when this change began, and the gaps were invisible until a real
  frontend existed.
- Errors are actionable across the boundary rather than opaque strings (`ARCHITECTURE.md` §8.5).

### Negative
- The largest breaking API edit the project has made. Contained only because every consumer is
  in-workspace and the schema snapshot bumped in the same change.
- `Row.size` now carries two meanings — raw metadata for files, computed recursive total for
  directories once known — and reverts silently on the next watch update. Documented on the wire
  type; a discriminating field would be cleaner and needs a spec amendment.
- `PaneSnapshot.side` is redundant with its position in `left`/`right`, so the schema can express
  `left.side == Right`. An unrepresentable-state hole knowingly frozen into v2.

### Neutral
- Four gaps in this contract were found only when `helm-cli` became a genuine consumer: no
  completion signal, no chord-resolution query, no fuzzy parameter, and a workspace demanded but
  never read. **P2's real value is being the thing that finds these** — unit tests cannot, because
  in-process consumers can always reach past the boundary.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-2a-core-ui-state/`
- Specs: `openspec/specs/frontend-api/`, `openspec/specs/helm-cli-ls/`
- [ARCHITECTURE.md](../ARCHITECTURE.md) §6, §6.1
