## ADDED Requirements

### Requirement: API exposes multi-rename presets and external-editor override commands
`helm-api` SHALL expose `Query::MultiRenamePresets`, `MultiRenamePresetSnapshot`, preset save/load/delete commands, `file.multi_rename.edit_names_begin` / `edit_names_import`, and optional `explicit_names` override support on preview/apply, guarded by the API schema snapshot.

#### Scenario: API snapshot reflects multi-rename presets and override fields
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive multi-rename preset and override shapes match the committed snapshot
