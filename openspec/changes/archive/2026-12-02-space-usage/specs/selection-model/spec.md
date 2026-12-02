## MODIFIED Requirements

### Requirement: Directory size cache on listing rows
Helm SHALL store a successfully computed recursive directory byte total on that entry's listing row (`size`) for the current enumeration, so subsequent `query_window` results show the size without recomputing. The total comes from `select.toggle_size` or from a `done` space-usage scan total. The row SHALL mark that value as computed (`dir_size_computed`), so frontends can show it in the Size column and the selection summary counts it as known bytes. An uncomputed directory stays unmarked and counts as unknown size. A `select.toggle_size` value MUST be discarded when the listing's entry ids are reassigned (navigation or Rescan), consistent with selection reset rules. When the listed folder is inside a retained space-usage scan, its directory rows SHALL instead be refilled from that scan's `done` totals as they land. A total that is not `done` MUST NOT be marked computed.

#### Scenario: Size is queryable after Space on a directory
- **WHEN** `select.toggle_size` runs on a directory and the background walk
  completes
- **THEN** a later `query_window` for that listing reports the computed
  recursive size on that entry's row with `dir_size_computed = true`

#### Scenario: A metadata-only watch event keeps the cached size
- **WHEN** a computed size is present and a watch `Modified` for that
  directory re-stats it with the same object identity, flags and mtime
- **THEN** the row keeps its computed size with `dir_size_computed = true`

#### Scenario: Navigation drops the cached size
- **WHEN** a `select.toggle_size` size is present, no space-usage scan covers the folder, and the tab navigates to another directory
- **THEN** the previous listing's size cache is not applied to the new
  enumeration

#### Scenario: A retained scan refills sizes after navigation
- **WHEN** a space-usage scan of the folder completed, and the tab navigates away and back
- **THEN** the folder's directory rows report their scanned totals with `dir_size_computed = true`, without another walk
