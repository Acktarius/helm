# 0054. Session cursor and selection restore by basename

- **Status**: Accepted
- **Date**: 2026-08-04
- **Area**: helm-core / session restore
- **Related**: openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/, ADR-0011, ADR-0053
- **Amended**: 2026-08-06 — the rebind is conditional on the tab having opened
  its saved path (finding F66; see "Scope: only at the saved path" below)

- **Amended**: 2026-11-19 — [ADR-0146](0146-materialize-bounded-session-intent-at-write-time.md) bounds saved marks and supplies a useful initial cursor when a saved cursor cannot bind.

## Context

`EntryId` is stable only within one enumeration (ADR-0011). A restarted
process re-lists directories, so persisted cursor and selection cannot be
EntryIds. Session restore still needs a durable way to land the user near
the same rows after reopen.

## Decision

Persist cursor and selection in `session.toml` as **basenames** (lossy
display names of entries). After a restored tab’s listing settles, rebind
by first matching name; missing selection names are omitted. A missing cursor
falls back to the first available row when reading settles. Persist at most
1,000 selected names per tab; larger live selections save no marks. Do not
persist EntryIds or full relative paths for v1 cursor/selection.

### Scope: only at the saved path (amended 2026-08-06, finding F66)

A basename identifies an entry **within one directory**, so the rebind
applies only to a tab that actually opened the directory the names were
saved for. Restore falls back per tab to the caller’s safe local root when
a saved path cannot be opened — and also when it cannot be parsed, which
substitutes the safe root before any open is attempted, so that tab opens
exactly what it "preferred" and a `path == preferred` check would not
notice. Either way the tab is showing a different listing, where a matching
name belongs to an unrelated file; such a tab discards the saved cursor and
selection outright rather than resolving them there.

Discarded, not deferred: the names are not held in case the tab later
navigates to the saved path. A restored tab with no saved cursor uses the
freshly opened tab's own initial-row rule; a cursor that jumped to a remembered row on
some later navigation would be a surprise nobody asked for.

History, sort and hidden-entry visibility are unaffected by the fallback and
still apply — history is a list of paths, and sort/visibility are view
preferences. Only the basenames name entries, and only they are dropped.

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
- A tab whose saved directory is temporarily unreachable loses its remembered
  cursor and selection names. The fallback directory uses its own initial row;
  a same-name file there is not adopted as the remembered object (F66).

### Neutral
- Rebind may be pending until snapshot/flush/dirty after listing settles.

## References

- Archive: `openspec/changes/archive/2026-08-04-phase-2b-ii-session-restore/`
- Specs: `session-store`, `workspace-session`
- Sibling: ADR-0011 (EntryId scope), ADR-0053 (session store)
