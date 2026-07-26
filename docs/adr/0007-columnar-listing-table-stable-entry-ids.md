# 0007. Columnar listing table with stable `EntryId`s and permutation views

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: helm-core / listing engine
- **Related**: openspec/changes/archive/2026-07-26-phase-1-vfs-listing/, ADR-0002, ADR-0006

## Context

The listing engine must hold 100k entries within budget (enumerate < 150 ms, re-sort
< 50 ms, filter keystroke < 30 ms) while frontends hold only a bounded window (ADR-0002).
Sort, filter, and live watch updates all mutate the same listing that queries read, and
Phase 2's selection model needs entry identity that survives a re-sort.

## Decision

Store entries as a **struct-of-arrays keyed by a stable `EntryId` (u32)**: a name arena of
raw OS bytes with cached display and casefold, size/mtime columns, a flags bitfield, and a
free list for removals. **Sort produces a permutation vector; filter is a subset of that
permutation;** `query_window` reads the active view and returns a **generation counter**.
Enumeration streams into the table on a worker thread so partial results are queryable
immediately, and watch events **patch in place** (binary-search insert/remove against the
sort key, full re-sort past a pending threshold) under an **injected `Clock`** — consumers
receive `ListingUpdated { generation, total }`, never a re-listing.

## Alternatives considered

- **`Vec<Row>` + index vector** — rejected: row-of-struct cache behavior at 100k, and no
  stable identity across sort changes for selection to hang on.
- **Immutable snapshot generations** — rejected: allocation churn on every watch event in
  a directory under active change.
- **Chosen — columnar storage with permutation views.**

## Consequences

### Positive
- Meets the P1 budgets, and stable `EntryId`s give Phase 2 a selection model that
  survives sort and filter changes.
- Watch traffic stays proportional to what changed, never to directory size.

### Negative
- Materially more plumbing than a row vector, and **every new column touches several
  sites** (arena, query, patch, snapshot). Accepted consciously; mitigated by property
  tests over the view invariants and the ≥ 90% coverage gate.

### Neutral
- The injected `Clock` makes debounce deterministic in tests (stepped clock) and real in
  production (`SystemClock`).
- Collation is pinned by unit tests; locale-aware collation is explicitly deferred.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-1-vfs-listing/`
- Specs: `openspec/specs/listing-engine/`, `openspec/specs/frontend-api/`
- [ARCHITECTURE.md](../ARCHITECTURE.md) §5.3
