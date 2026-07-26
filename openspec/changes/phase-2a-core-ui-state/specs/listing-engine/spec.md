## MODIFIED Requirements

### Requirement: Windowed listing with stable order
`helm-core` SHALL store listings in a columnar table (names, sizes, mtimes, flags in parallel columns) keyed by stable `EntryId`s, and expose `query_window(offset, len) → WindowResult` reading through the active sort/filter view. Default order: directories first, then files, natural-ordered (`file2` before `file10`), case-insensitive by name. `WindowResult` SHALL carry the listing's generation counter alongside `rows` and `total`. The table MUST remain unaware of selection and cursor state: rows it produces carry selection-neutral defaults (`selected = false`, absent `cursor_index`), and the workspace session layer above it is authoritative for decorating windows with the tab's selection and cursor.

#### Scenario: Window subset and bound
- **WHEN** `query_window` is called with offset and len
- **THEN** returned rows are a contiguous subset of the active view in view order and `rows.len() ≤ len`

#### Scenario: Stable IDs survive mutation
- **WHEN** entries are added and removed via watch patches
- **THEN** surviving entries keep their `EntryId`s. This holds for in-place patching only: a `Rescan` event re-enumerates the directory from scratch and reassigns every `EntryId`, which is the documented exception — consumers holding ids across a `Rescan` must re-resolve them.

#### Scenario: Table emits selection-neutral rows
- **WHEN** `query_window` is called directly on the listing table
- **THEN** every row reports `selected = false` and the result reports no cursor, regardless of any tab's selection state

#### Scenario: Session layer decorates the window
- **WHEN** a window is requested through a tab that has entries selected and a cursor set
- **THEN** the returned rows reflect that tab's selection and cursor, decorated above the table
