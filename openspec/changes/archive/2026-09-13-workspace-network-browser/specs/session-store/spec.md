## MODIFIED Requirements

### Requirement: Session persists in a versioned, human-readable store

Helm SHALL persist workspace session state in a typed TOML file named
`session.toml` at the platform data directory (the same root
`settings.toml` and `connections.toml` use). The file SHALL carry a
top-level integer `version` (`2` for typed routes; legacy `1` remains readable) and SHALL record:

- `active_side` (`"left" | "right"`)
- optional `quick_view_enabled` (`bool`; absent means disabled)
- per pane: ordered tab list and `active_tab` index
- per tab: typed `route` (File, Network or Server); File carries its VPath and trustworthy remote endpoint/relative-path identity when known; optional `cursor_name` (basename),
  `selected_names` (basename list), `history_back` and `history_forward`
  (bounded typed-route lists)

The schema SHALL live next to the loader in `helm-core`. Cursor and
selection MUST be stored as basenames, not `EntryId`s. Legacy v1 paths/history SHALL migrate to File routes, preserving optional sort/hidden preferences and all other existing state. No remote identity SHALL be guessed from a friendly label. New route parameters SHALL contain no secrets; unknown route kinds and versions SHALL fail typed rather than being coerced to local paths.

#### Scenario: Round trip preserves structure

- **WHEN** a session with two tabs on the left, one on the right, active
  side right, cursor and selection names, and non-empty history stacks is
  saved and loaded again
- **THEN** all of those fields come back exactly

#### Scenario: First flush creates the file

- **WHEN** no `session.toml` exists and a session flush runs
- **THEN** the file is created with `version = 2` and the captured fields

#### Scenario: Quick-view enablement round-trips

- **WHEN** a session is saved while quick view is enabled and loaded again
- **THEN** the loaded session reports quick view enabled

#### Scenario: A session file without the quick-view field loads disabled

- **WHEN** a session file with no `quick_view_enabled` key is loaded
- **THEN** the session loads without error and quick view is disabled

## ADDED Requirements

### Requirement: Session route migration is atomic and reversible
The loader SHALL validate the complete legacy snapshot before conversion, retain a pre-migration backup on first successful conversion, and write the new snapshot atomically. Missing/corrupt store boot behavior, basename selection rules and sorting defaults SHALL remain intact. Documentation SHALL explain that downgrade to a legacy binary requires restoring the backup and loses subsequent edits.

#### Scenario: Interrupted conversion
- **WHEN** a write fails during first v1-to-v2 conversion
- **THEN** the complete legacy file remains usable and no partial new store replaces it

#### Scenario: Unsupported route
- **WHEN** a route kind is unknown
- **THEN** a typed error is surfaced without opening that value through LocalProvider
