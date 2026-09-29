## ADDED Requirements

### Requirement: The terminal Favorites picker presents places through shared contracts
The TUI Favorites picker and manager SHALL use core's observations and commands to present the following, and SHALL NOT keep their own store, ranking or activation logic:
- pair rows with both sides, their targets and preset summaries
- the pair Open, Open in current tabs and Open swapped actions
- Open group as tabs with its eligible count and the truncation confirmation
- Add both panes as pair
- Undo open feedback
- manager fields for kind, sides and presets

Actions SHALL have visible hints that work in every terminal, so no action depends on modifier combinations a terminal cannot distinguish. Detail views SHALL show each target in full. The existing picker's query, selected ID and editor draft SHALL survive a resize.

#### Scenario: Terminal pair opening preserves source tabs
- **WHEN** a pair is opened from the terminal picker while the active tabs have marked files
- **THEN** each pane shows its side's target in a new or reused tab, and the prior tabs keep their folders and marks

#### Scenario: Narrow terminal keeps both sides inspectable
- **WHEN** the terminal is resized to a narrow width while a pair row is selected
- **THEN** the selection stays on that pair, and a detail view shows both complete targets and their preset summaries

### Requirement: The real TUI binary proves place workflows
The PTY acceptance loop SHALL cover these place workflows against an isolated store:
- adding a pair from both panes
- setting a preset
- restarting the binary
- opening the pair
- opening a group as tabs
- Undo open

The loop SHALL assert the exact target listings, the tab strips, the newest-file cursor and the persisted records.

#### Scenario: Restarted TUI opens a preset pair
- **WHEN** the TUI saves a pair with a newest-file preset, restarts against the same store, and opens the pair
- **THEN** both panes list their targets, and the preset side's cursor is on its newest file
