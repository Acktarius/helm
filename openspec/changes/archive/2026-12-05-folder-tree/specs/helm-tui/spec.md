## ADDED Requirements

### Requirement: The TUI renders the folder tree within its adaptive layout
The TUI SHALL render the tree from bounded `FolderTree` windows sized to the visible rows and re-query on `FolderTreeChanged`. A tree panel SHALL be drawn only while every visible pane keeps at least 40 columns for its file list; otherwise no panel tree is drawn and the footer SHALL name `Ctrl+F8` (in-pane tree) and the Commands palette. `tree.focus` at such widths SHALL show the tree in place of the active pane's file list until focus returns. In-pane tree mode SHALL work at every usable size. Node states SHALL be distinguishable with ASCII markers and named colors alone. All tree commands SHALL be reachable from the Commands palette.

#### Scenario: Narrow terminal falls back to the in-pane tree
- **WHEN** `ui.folder_tree` is `per_pane` and the terminal is 80×24
- **THEN** no tree column is drawn, both panes keep their file rows, and `Alt+F10` shows the tree in the active pane

#### Scenario: Wide terminal shows a tree column
- **WHEN** `ui.folder_tree` is `shared` and the terminal is 160×40
- **THEN** a tree column is drawn beside the panes and resizing to 80×24 removes it without changing paths, tabs, cursors or selections

#### Scenario: Plain terminal states stay readable
- **WHEN** the terminal has no color or box-drawing support
- **THEN** expanded, collapsed, loading, failed and unavailable nodes are distinguishable by ASCII markers
