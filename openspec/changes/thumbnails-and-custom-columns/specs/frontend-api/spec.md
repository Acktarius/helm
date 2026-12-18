## ADDED Requirements

### Requirement: API exposes pane view modes, column sets and thumbnails
`helm-api` SHALL expose additive `PaneViewMode`, `ColumnSetId`, `ThumbnailSize`, `WindowResult.columns` (`ColumnWindow`), `WindowResult.thumbnails` (`ThumbnailWindow`), `Query::Thumbnail { key }` answering `ThumbnailImage` (PNG as base64), `Event::EnrichmentChanged { tab, generation }`, `TabSnapshot` view fields (`view_mode`, `column_set`, `grid_columns`) and `UiSettingsSnapshot` fields (`thumbnail_size`, `thumbnail_cache_max_mb`, `default_column_set`), guarded by the API schema snapshot.

#### Scenario: API snapshot covers thumbnails and column sets
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** all additive view-mode, column-set and thumbnail shapes match the committed snapshot
