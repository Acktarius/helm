## ADDED Requirements

### Requirement: Computed directory sizes are cached on the listing
When a `select.toggle_size` directory-size job completes successfully, Helm
SHALL store the recursive byte total on that entry's listing row (`size`) for
the current enumeration so subsequent `query_window` results show the computed
size without recomputing. The value MUST be discarded when the listing's
entry ids are reassigned (navigation or Rescan), consistent with selection
reset rules.

#### Scenario: Size is queryable after Space on a directory
- **WHEN** `select.toggle_size` runs on a directory and the background walk
  completes
- **THEN** a later `query_window` for that listing reports the computed
  recursive size on that entry's row

#### Scenario: Navigation drops the cached size
- **WHEN** a computed size is present and the tab navigates to another
  directory
- **THEN** the previous listing's size cache is not applied to the new
  enumeration
