## ADDED Requirements

### Requirement: Thumbnail and column-set preferences live in UI settings
`settings.toml` SHALL support optional `ui.thumbnail_size` (`small` | `medium` | `large`, default `medium`), `ui.thumbnail_cache_max_mb` (whole MiB, 8 to 1024, default `64`) and `ui.default_column_set` (`default` | `media` | `permissions` | `git`, default `default`). Invalid values SHALL be refused with a fix hint, and each setting SHALL be reachable with `helm-cli settings set … --json --dry-run`.

#### Scenario: Enrichment settings default safely and persist
- **WHEN** the settings are omitted from `settings.toml`
- **THEN** `ui.thumbnail_size` is `medium`, `ui.thumbnail_cache_max_mb` is `64`, `ui.default_column_set` is `default`, and updates via `UpdateSettings` persist across reload
