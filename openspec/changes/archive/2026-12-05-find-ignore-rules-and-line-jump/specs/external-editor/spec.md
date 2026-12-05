## ADDED Requirements

### Requirement: External editor can open at a line

Helm SHALL accept an optional editor line-argument setting of argument templates using `{path}`, `{line}` and `{column}`. When a line is known and the setting is present, `file.edit` SHALL launch the editor with the expanded arguments as separate process arguments. Without the setting, the editor SHALL open the file as before.

#### Scenario: Line-aware launch

- **WHEN** the setting is `["--goto", "{path}:{line}:{column}"]` and the user edits a Find hit at line 42, column 7
- **THEN** the launcher receives `--goto` and `<path>:42:7` as two arguments

#### Scenario: No line form configured

- **WHEN** the setting is absent
- **THEN** the editor receives only the file path, as without a line
