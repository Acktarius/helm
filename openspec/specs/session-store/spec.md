# session-store Specification

## Purpose
TBD - created by archiving change phase-2b-ii-session-restore. Update Purpose after archive.
## Requirements
### Requirement: Session persists in a versioned, human-readable store

Helm SHALL persist workspace session state in a typed TOML file named
`session.toml` at the platform data directory (the same root
`settings.toml` and `connections.toml` use). The file SHALL carry a
top-level integer `version` (currently `1`) and SHALL record:

- `active_side` (`"left" | "right"`)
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

### Requirement: Load absence is defaults; corrupt load is typed; boot stays open

The loader SHALL treat a missing file as defaults (both panes on the safe
local root, one tab each, active side left, empty cursor/selection/history).
It SHALL return a typed error naming the problem when the file is malformed
TOML, has an unknown `version`, or has a field of the wrong type. Workspace
boot that uses the store for restore MUST still succeed when the loader
errors: it SHALL fall back to defaults and surface the reason rather than
aborting open. Fields that are absent SHALL take their defaults.

#### Scenario: Missing file yields defaults

- **WHEN** `session.toml` does not exist
- **THEN** loading succeeds with default dual-pane session state

#### Scenario: Malformed file returns a typed error

- **WHEN** `session.toml` contains invalid TOML
- **THEN** the loader returns an error naming the file and parse problem

#### Scenario: Boot with corrupt store still opens

- **WHEN** workspace open is asked to restore from a corrupt `session.toml`
- **THEN** the workspace opens on defaults and the corruption reason is
  surfaced (not silent reset without notice, and not a refused startup)

### Requirement: Saves are atomic

Saving the session SHALL write to a temporary file and rename it over the
target, so a crash mid-save cannot leave a truncated `session.toml`.

#### Scenario: Crash-safe save

- **WHEN** a save is interrupted
- **THEN** the previous complete file or the new complete file is on disk,
  never a partial one

### Requirement: Session store is drivable headless

Every session load, query, and flush SHALL be possible through `helm-cli`
without a running desktop shell (P2). The CLI SHALL accept an injectable
`--session-store` path (default `data_dir()/session.toml`) on the workspace
entry point.

#### Scenario: Flush and restore via CLI

- **WHEN** `helm-cli workspace` opens with a temp `--session-store`, mutates
  panes/tabs/cursor/selection/history, flushes, exits, and reopens with the
  same store
- **THEN** the restored session matches the flushed snapshot for those fields

