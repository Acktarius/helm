## ADDED Requirements

### Requirement: API carries create-and-open flag and setting
`helm-api` SHALL expose optional `open_in_editor` on `file.create` arguments and `open_created_file_in_editor` on `ToolsSettingsSnapshot` and `Command::UpdateSettings`, maintaining backward compatibility for callers omitting these fields.

#### Scenario: Schema snapshot reflects additive ergonomics fields
- **WHEN** `helm-api` contract snapshot tests run
- **THEN** the updated `ToolsSettingsSnapshot` and `UpdateSettings` shapes match the committed snapshot
