## ADDED Requirements

### Requirement: API exposes active edit sessions and sync/discard/close commands
`helm-api` SHALL expose `Query::EditSessions`, `EditSessionSnapshot` (session id, source route/path, temp path, state, dirty/conflict flags, last error), `edit_session.sync` / `edit_session.discard` / `edit_session.close` commands, and additive `ToolsSettingsSnapshot` fields, guarded by the API schema snapshot.

#### Scenario: API snapshot covers edit-session contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** `Query::EditSessions`, `EditSessionSnapshot`, and `ToolsSettingsSnapshot` match the committed snapshot
