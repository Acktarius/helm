## ADDED Requirements

### Requirement: Thumbnail, column-set, and Git enrichment preferences live in UI settings
`settings.toml` SHALL support optional `ui.thumbnail_size` (`small` | `medium` | `large`, default `medium`), `ui.thumbnail_cache_max_mb` (default `256`), `ui.default_column_set` (default `"default"`), and `ui.git_status_enabled` (bool, default `false`).

#### Scenario: Enrichment settings default safely and persist
- **WHEN** enrichment settings are omitted from `settings.toml`
- **THEN** `ui.git_status_enabled` defaults to `false`, `ui.default_column_set` defaults to `"default"`, and updates via `UpdateSettings` persist across reload
