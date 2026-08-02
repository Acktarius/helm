## ADDED Requirements

### Requirement: file.edit opens the external editor
The command registry SHALL contain a stable `file.edit` command that opens the
configured external editor for a caller-supplied path or, when the path is
omitted/empty, the active pane cursor file. Argument schema MUST allow an
optional path. Behaviour MUST match the `external-editor` capability (resolve
editor, `to_os_path`, refuse non-local/directories).

#### Scenario: file.edit is discoverable
- **WHEN** the registry is enumerated and searched for edit
- **THEN** `file.edit` is offered

#### Scenario: file.edit with path is invokable by id
- **WHEN** `file.edit` is dispatched with a valid local file path and an
  editor is configured
- **THEN** the external editor launcher is invoked for that path

#### Scenario: file.edit without path uses cursor
- **WHEN** `file.edit` is dispatched with omitted path and the active cursor
  is a local file
- **THEN** the launcher is invoked for the cursor file's OS path
