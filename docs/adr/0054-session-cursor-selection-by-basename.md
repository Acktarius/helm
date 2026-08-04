# 0054. Session cursor and selection restore by basename

- **Status**: Accepted
- **Date**: 2026-08-04
- **Area**: helm-core / session restore
- **Related**: openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/, ADR-0011, ADR-0053

## Context

`EntryId` is stable only within one enumeration (ADR-0011). A restarted
process re-lists directories, so persisted cursor and selection cannot be
EntryIds. Session restore still needs a durable way to land the user near
the same rows after reopen.

## Decision

Persist cursor and selection in `session.toml` as **basenames** (lossy
display names of entries). After a restored tab’s listing settles, rebind
by first matching name; missing names drop to absent cursor / omitted
selection entries. Do not persist EntryIds or full relative paths for
v1 cursor/selection.

## Alternatives considered

- **Persist EntryIds** — rejected: invalid across re-enumeration
  (ADR-0011).
- **Persist relative path from tab root** — rejected for v1: listings are
  keyed by basename today; relative paths add schema without matching
  current row identity.
- **Drop cursor/selection on restore** — rejected: MVP exit requires
  cursor restore; selection is in the locked restore set.

## Consequences

### Positive
- Round-trip works across process restart without lying about EntryId
  stability.
- Matches how users and the list UI identify rows.

### Negative
- Duplicate basenames in one directory make rebind ambiguous (first match
  wins; rare for MVP).

### Neutral
- Rebind may be pending until snapshot/flush/dirty after listing settles.

## References

- Archive: `openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/`
- Specs: `session-store`, `workspace-session`
- Sibling: ADR-0011 (EntryId scope), ADR-0053 (session store)
