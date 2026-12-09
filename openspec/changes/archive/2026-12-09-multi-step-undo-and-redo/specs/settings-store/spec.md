## ADDED Requirements

### Requirement: Undo stack step and backup byte caps live in Ops settings
`settings.toml` SHALL support optional `ops.undo_max_steps` (bounded positive integer, default `20`, minimum `1`) and `ops.undo_backup_max_mb` (positive integer, default `512`). Out-of-range values MUST fail validation loudly.

#### Scenario: Undo stack settings default and persist
- **WHEN** `ops.undo_max_steps` and `ops.undo_backup_max_mb` are omitted from `settings.toml`
- **THEN** core loads `20` and `512`, and updates via `UpdateSettings` persist across reload
