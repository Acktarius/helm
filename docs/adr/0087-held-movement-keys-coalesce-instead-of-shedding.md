# 0087. Held movement keys coalesce instead of shedding

- **Status**: Accepted
- **Date**: 2026-08-31
- **Area**: desktop shell / keyboard routing
- **Related**: openspec/changes/archive/2026-08-31-perf-scroll-and-flicker/,
  ADR-0079, ADR-0011

## Context

Holding Up, Down, PgUp, or PgDn in the desktop panel scrolled far below the
OS key-repeat rate. Each press paid three serialized IPC round trips (chord
resolve, execute, window refetch), and the resolver then discarded most
auto-repeat once the queue backed up (`MOVEMENT_BACKLOG_LIMIT` and
`STALE_MOVEMENT_MS`). The optimistic preview from ADR-0079 covered only
single-row arrows, so paging felt idle until the dispatch returned.

Core already has multi-row relative moves with the same clamp semantics as N
single steps. The keymap can still rebind a named navigation key to any
command, so the frontend must not invent cursor motion from DOM key names.

## Decision

While a movement dispatch is in flight, absorb further bare movement presses
into an ordered queue. Combine adjacent same-direction, same-pane relative
presses into one multi-row run; start a new run on a direction or pane
change; let Home/End discard earlier queued movement for that pane. Drain as
`cursor.page_up` / `cursor.page_down {rows}` and `cursor.first` /
`cursor.last`. Remove the shed limits. Movement never continues on a timer.

Cache a bare movement chord's core resolution for the duration of that
physical key hold. Invalidate on keyup, window blur, and any non-movement
feed. Never cache `Pending`, `Unbound`, or a command outside the supported
cursor set. A rebound navigation key takes the ordinary path on every press.

Extend the ADR-0079 preview so page commands and absorbed presses step at
input rate. Each real combined dispatch publishes one executed outcome that
carries its normalized row count, so the viewport moves by the same rows as
the core cursor.

## Alternatives considered

- **Widen the shed limits** — rejected because input is still dropped and
  pacing still follows round-trip rate.
- **One signed net delta for the whole burst** — rejected because clamping
  makes mixed directions at an edge land wrong (Up then Down from row 0 is
  row 1, not row 0).
- **Time-debounce the key stream** — rejected because it adds latency to a
  single press.
- **Resolve the keymap in the frontend** — rejected because that would make
  the UI a second keymap and ignore user rebinds.

## Consequences

### Positive

- Held movement advances by every delivered press and stops promptly on
  keyup (at most the in-flight dispatch plus one combined run).
- One resolve round trip per physical hold; paging previews at input rate.
- User rebinds of named navigation keys keep their mapped command.

### Negative

- A coalesced arrow hold lands as a page command, so per-row side effects
  (quick-view sync, session capture) run once per run rather than once per
  row.
- After keyup, already-queued movement may still flush.

### Neutral

- Multi-chord prefixes and non-movement keys bypass the coalescer.
- helm-tui and helm-cli key handling are unchanged.

## References

- Archive: openspec/changes/archive/2026-08-31-perf-scroll-and-flicker/
- Promoted spec: openspec/specs/desktop-shell/spec.md
- ADR-0079 (optimistic cursor preview)
