# helm-tui delta — feed outcome is the find-results pane

## MODIFIED Requirements

### Requirement: Search result navigation and actions preserve ownership
While results own focus, Up/Down, PgUp/PgDn, Home, and End SHALL move the highlighted absolute hit with saturating bounds and bounded paging without moving a pane cursor. Enter SHALL dispatch `find.jump` for the highlighted absolute index, and `f` SHALL dispatch `find.feed_to_listbox`. The TUI SHALL return to browse only after the chosen action succeeds.

#### Scenario: Page navigation moves only the result highlight
- **WHEN** the user pages through a result set larger than the visible viewport
- **THEN** the highlighted absolute hit and bounded result window change while both pane cursors and paths remain unchanged

#### Scenario: Enter jumps through core
- **WHEN** the user presses Enter on a valid highlighted result
- **THEN** the TUI dispatches `find.jump` with its absolute index and returns to panes showing the core-landed parent and cursor only after success

#### Scenario: Feed shows hits in the pane through core
- **WHEN** the user presses `f` with an active find session
- **THEN** the TUI dispatches `find.feed_to_listbox` and returns to panes where the fed pane lists the find hits (core find-results mode) only after success

#### Scenario: Failed result action retains search
- **WHEN** jump or feed is rejected
- **THEN** the search workspace, highlighted hit, and last-good result remain visible with the typed error
