## ADDED Requirements

### Requirement: UI entry-point commands succeed as no-ops

The workspace command registry SHALL dispatch `palette.open` and
`nav.history_list` successfully without mutating pane, tab, listing, hotlist,
or selection state. Those commands MUST NOT fail permanently with
`CommandNotWired`. (`panel.drive_menu` MAY remain unwired in this change.)

#### Scenario: palette.open succeeds without state change

- **WHEN** `palette.open` is dispatched on a live workspace
- **THEN** the dispatch succeeds and workspace path, tabs, and hotlist are
  unchanged

#### Scenario: nav.history_list succeeds without state change

- **WHEN** `nav.history_list` is dispatched on a live workspace
- **THEN** the dispatch succeeds and history stacks and current path are
  unchanged
