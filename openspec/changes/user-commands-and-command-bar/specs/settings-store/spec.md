## ADDED Requirements

### Requirement: Command bar visibility and pinned toolbar commands persist in settings
`settings.toml` SHALL support optional `ui.command_bar_visible: bool` (default `false`) and `ui.pinned_commands: Vec<String>` (default empty), failing fast on invalid entries.

#### Scenario: Command bar defaults to hidden and persists when enabled
- **WHEN** `ui.command_bar_visible` is omitted from `settings.toml`
- **THEN** core loads `false`, and setting it to `true` via `UpdateSettings` persists across reload
