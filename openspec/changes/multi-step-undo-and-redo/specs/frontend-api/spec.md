## ADDED Requirements

### Requirement: API exposes redo command and bounded undo/redo stack summaries
`helm-api` SHALL expose `file.redo`, redo availability/reason fields, bounded undo/redo stack summary lists on `UndoStatusSnapshot`, and additive `OpsSettingsSnapshot` fields (`undo_max_steps`, `undo_backup_max_mb`), guarded by the API schema snapshot.

#### Scenario: API snapshot covers multi-step undo and redo contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** `UndoStatusSnapshot` and `OpsSettingsSnapshot` match the committed snapshot
