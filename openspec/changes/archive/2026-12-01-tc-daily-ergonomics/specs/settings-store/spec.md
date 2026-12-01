## ADDED Requirements

### Requirement: Open created file in editor is a typed Tools setting
`settings.toml` SHALL support optional boolean `tools.open_created_file_in_editor` defaulting to `false`. Missing fields in existing config files SHALL deserialize as `false` without breaking schema compatibility.

#### Scenario: Setting persists and defaults to false
- **WHEN** `tools.open_created_file_in_editor` is omitted from `settings.toml`
- **THEN** core loads it as `false`, and updating it to `true` via `UpdateSettings` persists across reload
