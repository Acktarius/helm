## ADDED Requirements

### Requirement: Folder contexts and captured transfer destinations cross as validated data

The API SHALL expose these contracts. Shared schema snapshots and the CLI, desktop and TUI consumers SHALL agree on the added contract, and omitting every new optional field SHALL keep existing callers' behavior.

- **Clearing marks:** a `select.clear` command that clears every mark in the addressed tab, including filter-hidden marks, without moving the cursor.
- **Folder context:** `select.context_prepare` SHALL accept a folder request that returns a typed folder scope identifying pane, tab, listing source identity and directory path, without moving the cursor or changing marks. `select.context_validate` SHALL refuse that scope once its tab, directory or listing source changes. A mark change or a new listing generation from sorting or streaming SHALL NOT make it stale.
- **Folder Properties:** a query and a command SHALL route Properties for a captured folder scope to the folder itself, never to the chosen set.
- **Transfer destinations:** `file.copy` and `file.move` SHALL accept an optional captured destination (pane, tab, directory path, optional listing source identity and optional row identity: index, generation and entry token). `FileDestination` SHALL carry the same optional source and row identity. Core SHALL resolve the destination before any job is queued:
  - a real child directory row targets that directory
  - an ordinary file row or no row targets the directory itself
  - a synthetic parent row, a same-pane internal transfer, or any stale tab, directory, source, generation or entry token SHALL be refused with a typed refusal, and no job SHALL be queued

#### Scenario: Omitted destination keeps the other-pane target
- **WHEN** `file.copy` or `file.move` is executed with no arguments
- **THEN** the job targets the opposite pane's current directory exactly as before

#### Scenario: Stale captured destination queues nothing
- **WHEN** a destination captured for a child directory row is submitted after that row was replaced or its pane navigated
- **THEN** the command returns a typed stale refusal and no job is queued, including none to the pane directory

#### Scenario: Folder scope ignores mark changes but not navigation
- **WHEN** marks change after a folder scope was prepared, and later the tab navigates to another directory
- **THEN** validation succeeds after the mark change and refuses after the navigation

#### Scenario: Clearing marks keeps the cursor
- **WHEN** `select.clear` runs in a tab with visible and filter-hidden marks
- **THEN** no marks remain and the cursor identity is unchanged
