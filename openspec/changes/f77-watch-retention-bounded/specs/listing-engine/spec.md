# listing-engine Specification (delta)

## MODIFIED Requirements

### Requirement: Watch-driven in-place patching
The engine SHALL consume the provider's `WatchStream` on a worker thread, debounce (~50 ms) under an injected `Clock` (a deterministic stepped clock in tests, `SystemClock` in production) with a maximum batch age backstop so sustained traffic cannot starve delivery, and patch the table in place — per-event binary-search insert/remove/update against the sort key, with a full re-sort fallback past a pending-changes threshold. Each applied patch batch bumps the generation and emits a minimal `ListingUpdated` event; consumers MUST NOT receive a re-listing. A `Rescan` event triggers re-enumeration of the affected directory. Memory attributable to watch-driven patching — including entry-identity bookkeeping such as superseded-`EntryId` tracking — SHALL be bounded by the live listing state and the set of ids still reachable from live views, queries, or persisted cursors, not by cumulative event count; identity guarantees (stale ids refused with their typed error, never recycled onto a different entry; cursor follows its entry across patches) hold unchanged for retired entries.

#### Scenario: Created file appears in place
- **WHEN** a watched directory gains a file while sorted by name
- **THEN** after debounce the entry appears at its correct sorted position and `ListingUpdated` carries the new generation and total

#### Scenario: Debounce coalesces bursts
- **WHEN** many events arrive within one debounce window under the deterministic clock
- **THEN** the table is patched once and a single `ListingUpdated` is emitted

#### Scenario: Sustained churn does not grow memory with event count
- **WHEN** a bounded set of entries is created, modified, renamed, and deleted repeatedly for many events under a watched listing
- **THEN** memory attributable to the patching pipeline is bounded by the live listing and reachable ids, and does not grow linearly with the cumulative event count

#### Scenario: Retired superseded ids are still refused
- **WHEN** a command targets an `EntryId` whose bookkeeping entry was retired by the boundedness mechanism
- **THEN** the command is refused with the same typed stale-id error, and the id is never reused for a different entry
