## ADDED Requirements

### Requirement: Remote edit sync mode and size cap live in Tools settings
`settings.toml` SHALL support optional `tools.remote_edit_sync_mode` (`"prompt"` default or `"auto"`) and `tools.remote_edit_max_bytes` (positive integer byte cap, default 64 MiB). Invalid values SHALL fail fast on load/update with typed validation errors.

#### Scenario: Remote edit settings default and persist
- **WHEN** `tools.remote_edit_sync_mode` and `tools.remote_edit_max_bytes` are omitted from `settings.toml`
- **THEN** core loads `"prompt"` and 67108864 bytes, and updates via `UpdateSettings` persist across reload
