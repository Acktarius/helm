## ADDED Requirements

### Requirement: Create-file optionally launches the external editor after clean publish
`file.create` SHALL accept an optional boolean `open_in_editor`. When omitted, Helm SHALL use `tools.open_created_file_in_editor` (default `false`). When effective `open_in_editor` is `true`, Helm SHALL launch the resolved F4 external editor on the created path only after the create job publishes cleanly. If creation fails or is cancelled, no editor SHALL be launched. If creation succeeds on a non-local provider where external editing is unsupported, creation SHALL remain successful and Helm SHALL surface the typed non-local editor notice.

#### Scenario: Create-and-open launches the configured editor
- **WHEN** `file.create` runs on a local directory with `name = "draft.txt"` and `open_in_editor = true`
- **THEN** `draft.txt` is published as an empty file and the platform editor port is invoked with `draft.txt`'s OS path

#### Scenario: Failed create does not launch the editor
- **WHEN** `file.create` runs with `open_in_editor = true` against an already existing filename
- **THEN** the create job fails with a conflict error and the platform editor port is not invoked
