## MODIFIED Requirements

### Requirement: Bounded list window query
The frontend API SHALL expose `Query::ListWindow { tab, offset, len }` — addressed by opaque `TabId`, not by path — returning `WindowResult { rows, total, generation, cursor_index, complete }` where `rows.len()` MUST NOT exceed the requested `len`. `Row` SHALL carry `name`, `size`, `is_dir`, `mtime`, `is_symlink`, `is_hidden`, `selected`, and `dir_size_computed`. `dir_size_computed` SHALL be `true` only for a directory row whose `size` is a recursive total computed by `select.toggle_size` or a `done` total of a retained space-usage scan, and `false` for files, the parent entry, and directories whose `size` is the provider's raw metadata (ADR-0149); it defaults to `false` when absent. `cursor_index` SHALL be the cursor's position in the current view after sort and filter, and MUST be absent when the cursor's entry is not in the active view. `complete` SHALL report whether the owning tab's enumeration has finished landing every entry, so a consumer with no in-process handle to poll (a remote frontend has no local `ListingSession`) can still tell whether the window may still grow or reorder. When a retained space-usage scan covers the tab's folder, `WindowResult` SHALL also carry an optional `usage` decoration. It holds the scan's run state, its finish time, whether the folder's detail was retained, the folder total and its state, and the finished/total count of direct subfolders. It also holds one entry per returned row, in the same order as `rows`, with that row's usage state, bytes and optional share in basis points. The decoration SHALL be absent when no scan covers the folder, and when the window shows find results. An older consumer that ignores the field keeps its current behaviour. Carrying selection, cursor, and completion in the window result is required so a frontend can repaint (and know whether to expect more) from a single round trip.

#### Scenario: Window respects len
- **WHEN** a consumer requests `ListWindow` with `len = N`
- **THEN** the returned `WindowResult.rows` contains at most `N` entries

#### Scenario: Generation returned
- **WHEN** a consumer requests `ListWindow`
- **THEN** the result carries the listing's current generation counter

#### Scenario: Window addressed by tab
- **WHEN** two tabs are open on different directories and each is queried by its `TabId`
- **THEN** each result reflects its own tab's directory, with no path disambiguation required

#### Scenario: Selection and cursor ride along
- **WHEN** entries are selected and the cursor is set, then a window covering them is requested
- **THEN** those rows report `selected = true` and `cursor_index` gives the cursor's view position

#### Scenario: Cursor absent when filtered out
- **WHEN** the cursor's entry is excluded by the active filter and a window is requested
- **THEN** `cursor_index` is absent

#### Scenario: Computed directory size is distinguishable from raw metadata
- **WHEN** a window covers a directory before and after `select.toggle_size` computed its recursive size
- **THEN** the row reports `dir_size_computed = false` before, and `dir_size_computed = true` with the computed total in `size` after

#### Scenario: Completion flag reflects streaming state
- **WHEN** a tab's enumeration is still landing batches and `ListWindow` is requested
- **THEN** `complete` is `false`; once the stream ends, a later `ListWindow` for the same tab reports `complete = true`

#### Scenario: Usage decoration rides along with covered windows
- **WHEN** a retained space-usage scan covers a tab's folder and a window is requested
- **THEN** the result carries `usage` with exactly one entry per returned row, in row order

#### Scenario: No decoration without a scan
- **WHEN** no space-usage scan covers a tab's folder and a window is requested
- **THEN** the result carries no `usage` field

## ADDED Requirements

### Requirement: Space-usage events are invalidation-shaped
The frontend API SHALL expose `Event::SpaceUsageChanged { generation }` when the retained space-usage scan's state changes. The event MUST be global: it MUST NOT invent a pane or tab, and MUST carry no paths, sizes or progress figures. A consumer that misses it MUST be able to recover the current state by querying the windows it shows. Events SHALL be coalesced to at most four per second, plus one when the scan finishes, is cancelled, or is cleared. The JSON Schema snapshot and generated desktop types SHALL guard the additive event shape.

#### Scenario: Progress emits a query address, not data
- **WHEN** a running scan finishes another directory
- **THEN** the next emitted event carries only a newer monotonic generation, and a window query returns the updated usage decoration

#### Scenario: A missed event is recoverable
- **WHEN** a consumer discards every `SpaceUsageChanged` event and queries a covered window after the scan finished
- **THEN** the window reports the final usage state
