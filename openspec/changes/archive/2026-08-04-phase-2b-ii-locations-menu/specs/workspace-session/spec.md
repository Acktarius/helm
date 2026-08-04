## MODIFIED Requirements

### Requirement: UI entry-point commands succeed as no-ops

The workspace command registry SHALL dispatch `palette.open`,
`nav.history_list`, and `panel.drive_menu` successfully without mutating pane,
tab, listing, hotlist, selection, or locations state. Those commands MUST NOT
fail permanently with `CommandNotWired`. `panel.drive_menu` MUST accept
`PaneArgs` and ignore the pane for mutation purposes (the shell uses it to
target the overlay).

#### Scenario: palette.open succeeds without state change

- **WHEN** `palette.open` is dispatched on a live workspace
- **THEN** the dispatch succeeds and workspace path, tabs, and hotlist are
  unchanged

#### Scenario: nav.history_list succeeds without state change

- **WHEN** `nav.history_list` is dispatched on a live workspace
- **THEN** the dispatch succeeds and history stacks and current path are
  unchanged

#### Scenario: panel.drive_menu succeeds without state change

- **WHEN** `panel.drive_menu` is dispatched with `pane=left` on a live
  workspace
- **THEN** the dispatch succeeds and pane paths, tabs, and the locations
  registry are unchanged
