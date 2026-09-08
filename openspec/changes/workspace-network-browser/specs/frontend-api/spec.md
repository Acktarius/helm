## ADDED Requirements

### Requirement: Network catalogue and pane routes cross the API as bounded typed data
The API SHALL expose catalogue windows, observation generations, typed route/history queries and route actions with explicit capabilities. Catalogue queries SHALL support 64 default/256 maximum rows and count-only reads and reject oversized windows. File-only queries SHALL reject non-file routes with typed errors; events SHALL remain invalidation-shaped. Existing File commands/queries SHALL retain their meanings; schema snapshots, generated bindings and all exhaustive desktop/CLI/TUI consumers SHALL update together with an explicit compatibility narrative for route union changes.

#### Scenario: Same route facts
- **WHEN** CLI and desktop query the same catalogue generation
- **THEN** identities, capabilities, order and completeness agree

#### Scenario: Catalogue queried as files
- **WHEN** a legacy file-window caller targets Network
- **THEN** it receives a typed not-file-route result, never the previous File listing

#### Scenario: Missed invalidation
- **WHEN** a client misses a discovery update and re-queries
- **THEN** the authoritative snapshot recovers current facts without replay
