## ADDED Requirements

### Requirement: File panel renders Branch View state and relative paths
When a tab's active pane mode is Branch View, the file panel SHALL display a clear Branch View indicator showing the branch root, live scan/unreadable progress while enumerating, a relative-path hint or column for visible rows, and an exit control returning to the underlying directory without losing tab history.

#### Scenario: Branch View banner and exit return to underlying folder
- **WHEN** Branch View is active on `/proj` and the user activates exit or `Ctrl+B`
- **THEN** the panel returns to `/proj`'s normal directory listing with its folder route intact
