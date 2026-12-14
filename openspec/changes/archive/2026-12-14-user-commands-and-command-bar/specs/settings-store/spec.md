## ADDED Requirements

### Requirement: Pinned toolbar commands persist in settings
`settings.toml` SHALL support optional `ui.pinned_commands: Vec<String>` (default empty, additive in schema v1, capped and validated against command ID rules), failing fast on invalid entries and reachable from Desktop Settings, Settings search, and `helm-cli settings --dry-run --json`.

#### Scenario: Pinned commands default to empty and persist when updated
- **WHEN** `ui.pinned_commands` is omitted from `settings.toml`
- **THEN** core loads an empty list, and updating it via `SetPinnedCommands` or `UpdateSettings` persists across reload
