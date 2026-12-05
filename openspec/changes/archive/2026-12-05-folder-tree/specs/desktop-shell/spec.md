## ADDED Requirements

### Requirement: The desktop renders the folder tree panel from core windows
When `ui.folder_tree` is `shared`, the desktop SHALL render one tree column at the workspace's left edge; when `per_pane`, one tree column beside each pane; when `off`, none, except the temporary tree `tree.focus` shows. The shell SHALL render only rows from `FolderTree` windows sized to the visible viewport, re-query on `FolderTreeChanged`, and hold no tree data of its own beyond the current window. The tree SHALL use the accessible tree pattern (tree role, expanded state, level, roving focus) and show each node state distinctly: not loaded, loading, slow, stalled with a cancel by collapsing, no subfolders, truncated with "Open in pane", failed and unavailable with their reasons. Keys SHALL be forwarded to core for resolution. A mouse click on an expander SHALL dispatch `tree.expand` or `tree.collapse`; a click on a name SHALL dispatch `tree.open {"target":"default"}`; the context menu SHALL offer Open, Open in other pane and Reload. The tree column width SHALL be presentation state held by the shell for the session.

#### Scenario: Layout setting shows and hides columns
- **WHEN** `Ctrl+Shift+F8` is pressed three times from `off`
- **THEN** the desktop shows one tree column, then two, then none, and a fresh `Workspace` query reports unchanged pane paths, tabs, cursors and selections

#### Scenario: Slow remote node is visible and cancellable
- **WHEN** a remote node's load passes the stall threshold
- **THEN** the row shows the stalled state, and collapsing it removes the indicator and dispatches the cancel through core

#### Scenario: Temporary tree closes after opening
- **WHEN** the layout is `off`, `Alt+F10` is pressed, and `Enter` opens a node
- **THEN** the active pane navigates to the node, the temporary tree closes, and focus returns to that pane
