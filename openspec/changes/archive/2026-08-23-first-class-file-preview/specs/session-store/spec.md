# session-store delta: first-class-file-preview

## MODIFIED Requirements

### Requirement: Session persists in a versioned, human-readable store

Helm SHALL persist workspace session state in a typed TOML file named
`session.toml` at the platform data directory (the same root
`settings.toml` and `connections.toml` use). The file SHALL carry a
top-level integer `version` (currently `1`) and SHALL record:

- `active_side` (`"left" | "right"`)
- optional `quick_view_enabled` (`bool`; absent means disabled)
- per pane: ordered tab list and `active_tab` index
- per tab: `path` (VPath string form), optional `cursor_name` (basename),
  `selected_names` (basename list), `history_back` and `history_forward`
  (path string lists)

The schema SHALL live next to the loader in `helm-core`. Cursor and
selection MUST be stored as basenames, not `EntryId`s. Sort and filter
MUST NOT be required fields in v1.

#### Scenario: Round trip preserves structure

- **WHEN** a session with two tabs on the left, one on the right, active
  side right, cursor and selection names, and non-empty history stacks is
  saved and loaded again
- **THEN** all of those fields come back exactly

#### Scenario: First flush creates the file

- **WHEN** no `session.toml` exists and a session flush runs
- **THEN** the file is created with `version = 1` and the captured fields

#### Scenario: Quick-view enablement round-trips

- **WHEN** a session is saved while quick view is enabled and loaded again
- **THEN** the loaded session reports quick view enabled

#### Scenario: A session file without the quick-view field loads disabled

- **WHEN** a session file with no `quick_view_enabled` key is loaded
- **THEN** the session loads without error and quick view is disabled
