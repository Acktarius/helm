## MODIFIED Requirements

### Requirement: External editor is resolved from the environment

Helm SHALL resolve the external editor program from the configured editor
setting when that setting is present and non-empty, and otherwise from the
process environment, preferring `VISUAL` when set and non-empty, otherwise
`EDITOR`. When none of the three yields a non-empty value, open MUST fail with
a typed `EditorNotConfigured` (or equivalent) error that names the setting and
both variables in its message or hint. Helm MUST NOT open an internal editor
in this capability.

The configured setting takes precedence because it is the more specific
choice: a user who names an editor in Helm's own settings has expressed a
preference about Helm, while `VISUAL` and `EDITOR` are machine-wide defaults.

#### Scenario: The configured editor wins over the environment

- **WHEN** the editor setting is set to a program, `VISUAL` and `EDITOR` are
  set to different programs, and `file.edit` succeeds for a local file
- **THEN** the launcher is invoked with the configured program

#### Scenario: VISUAL wins over EDITOR

- **WHEN** the editor setting is empty or absent, both `VISUAL` and `EDITOR`
  are set to non-empty distinct programs, and `file.edit` succeeds for a local
  file
- **THEN** the launcher is invoked with the `VISUAL` program

#### Scenario: EDITOR used when VISUAL missing

- **WHEN** the editor setting is empty or absent, `VISUAL` is unset or empty,
  and `EDITOR` is set
- **THEN** the launcher is invoked with the `EDITOR` program

#### Scenario: An empty setting falls through rather than failing

- **WHEN** the editor setting is present but empty and `VISUAL` is set
- **THEN** the launcher is invoked with the `VISUAL` program

#### Scenario: Missing editor is typed failure

- **WHEN** the editor setting is empty or absent and neither `VISUAL` nor
  `EDITOR` is set to a non-empty value
- **THEN** `file.edit` fails with a typed not-configured error and no process
  is spawned
