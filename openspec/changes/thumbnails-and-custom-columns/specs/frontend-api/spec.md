## ADDED Requirements

### Requirement: API exposes pane view modes, column sets, thumbnails, and lazy enrichment
`helm-api` SHALL expose additive `PaneViewMode`, `ColumnSetId`, `Query::VisibleEnrichment`, `Query::Thumbnails`, `view.thumbnails_toggle`, `view.column_set`, and `UiSettingsSnapshot` enrichment fields, guarded by the API schema snapshot.

#### Scenario: API snapshot covers thumbnails, custom columns, and Git enrichment
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** all additive view-mode, column-set, thumbnail, and Git enrichment shapes match the committed snapshot
