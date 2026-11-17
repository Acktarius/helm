## MODIFIED Requirements

### Requirement: Windowed listing with stable order
`helm-core` SHALL store listings in a columnar table (names, sizes, mtimes, flags in parallel columns) keyed by stable `EntryId`s, and expose `query_window(offset, len) → WindowResult` reading through the active sort/filter view. Default order: directories first, then files, natural-ordered (`file2` before `file10`), case-insensitive by name. `WindowResult` SHALL carry the listing's generation counter alongside `rows` and `total`. The table MUST remain unaware of selection and cursor state: rows it produces carry selection-neutral defaults (`selected = false`, absent `cursor_index`), and the workspace session layer above it is authoritative for decorating windows with the tab's selection and cursor.

#### Scenario: Window subset and bound
- **WHEN** `query_window` is called with offset and len
- **THEN** returned rows are a contiguous subset of the active view in view order and `rows.len() ≤ len`

#### Scenario: Stable IDs survive mutation
- **WHEN** entries are added and removed via watch patches, or the directory is re-enumerated by a `Rescan`
- **THEN** surviving entries keep their `EntryId`s. An entry survives a `Rescan` when its name is still present and it is still the same object: its object identity, where both sides report one, is unchanged and it has not changed between file and directory. An entry that fails either test is treated as removed, and the new object under that name gets a new `EntryId`.

#### Scenario: Table emits selection-neutral rows
- **WHEN** `query_window` is called directly on the listing table
- **THEN** every row reports `selected = false` and the result reports no cursor, regardless of any tab's selection state

#### Scenario: Session layer decorates the window
- **WHEN** a window is requested through a tab that has entries selected and a cursor set
- **THEN** the returned rows reflect that tab's selection and cursor, decorated above the table

### Requirement: Watch-driven in-place patching
The engine SHALL consume the provider's `WatchStream` on a worker thread, debounce (~50 ms) under an injected `Clock` (a deterministic stepped clock in tests, `SystemClock` in production) with a maximum batch age backstop so sustained traffic cannot starve delivery, and patch the table in place — per-event binary-search insert/remove/update against the sort key, with a full re-sort fallback past a pending-changes threshold. Each applied patch batch bumps the generation and emits a minimal `ListingUpdated` event; consumers MUST NOT receive a re-listing. When the re-stat of a `Created` or `Modified` name reports that the path no longer exists, the engine SHALL remove that name and apply the rest of the batch, rather than re-enumerating the directory. A `Rescan` event triggers re-enumeration of the affected directory, and the engine SHALL reconcile the result into the existing table by name — refreshing survivors in place, removing names that are gone and inserting new ones — rather than replacing the table. A `Rescan` SHALL NOT advance the session's enumeration epoch. Memory attributable to watch-driven patching — including entry-identity bookkeeping such as superseded-`EntryId` tracking — SHALL be bounded by the live listing state and the set of ids still reachable from live views, queries, or persisted cursors, not by cumulative event count; identity guarantees (stale ids refused with their typed error, never recycled onto a different entry; cursor follows its entry across patches) hold unchanged for retired entries.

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

#### Scenario: A path gone before its re-stat is removed without a rescan
- **WHEN** a batch holds a `Created` event for a name whose re-stat reports not found, together with other events
- **THEN** that name is absent from the listing, the other events are applied, and the enumeration epoch is unchanged

#### Scenario: A rescan keeps surviving entries
- **WHEN** a `Rescan` re-enumerates a directory in which some entries were added, some removed and the rest unchanged
- **THEN** the unchanged entries keep their `EntryId`s, the removed names are gone, the added names are present in sorted position, sort, filter and hidden visibility are unchanged, and the enumeration epoch is unchanged

### Requirement: The active view pins a parent entry for non-root directories
When the listed directory has a parent, the active view SHALL expose a parent
entry as view index 0, ahead of the sort, and SHALL keep it there regardless of
the active sort key or direction. The entry SHALL be produced by the view, not
stored in the columnar table: it SHALL hold no `EntryId`, SHALL NOT be created,
removed or reordered by watch patching, and SHALL survive a `Rescan` without
re-resolution. The active filter SHALL NOT remove it. `WindowResult::total`
SHALL count content entries only, excluding the parent entry, so a caller's item
count stays comparable to what the provider enumerated. Whether a directory has
a parent SHALL be answered through the provider abstraction, not by inspecting
the path string, so archive, network and virtual roots each answer for
themselves. Like every other row the table emits, the parent entry SHALL be
selection-neutral, and the session layer above SHALL remain authoritative for
cursor and selection decoration.

#### Scenario: Parent entry leads the view under any sort
- **WHEN** a non-root directory is listed and the sort key or direction is changed
- **THEN** the parent entry remains at view index 0 and the content entries reorder beneath it

#### Scenario: Root directories have no parent entry
- **WHEN** the listed directory is a root for its provider
- **THEN** the view contains content entries only and no parent entry

#### Scenario: The filter narrows content but never removes the way out
- **WHEN** a substring filter is applied that matches no content entry
- **THEN** the view still contains the parent entry at index 0 and reports a content total of zero

#### Scenario: Totals exclude the parent entry
- **WHEN** a non-root directory containing nine entries is listed
- **THEN** `WindowResult::total` reports nine and the window's rows include the parent entry in addition to them

#### Scenario: Watch patching and rescan leave it alone
- **WHEN** entries are added and removed via watch patches, and then a `Rescan` re-enumerates the directory
- **THEN** the parent entry is still present at view index 0 and no `EntryId` was allocated for it
