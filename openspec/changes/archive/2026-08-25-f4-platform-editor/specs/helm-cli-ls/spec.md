## MODIFIED Requirements

### Requirement: edit opens the external editor headless

`helm-cli` SHALL expose an `edit` subcommand that opens the resolved external
editor for a path through the same `file.edit` / platform launcher stack used
by the keymap, not a parallel code path. Resolution MUST follow the
`external-editor` capability, including its supported-platform fallback. On
success the command MUST exit zero after the editor process is started. When
the path is non-local/archive, the target is a directory, or the resolved
program cannot be spawned, it MUST exit non-zero with an actionable error on
stderr.

#### Scenario: Edit launches an explicit editor for a local file

- **WHEN** an operator sets `EDITOR` or `VISUAL` to a program and runs
  `helm-cli edit <local-file>`
- **THEN** the command exits zero and the editor program is invoked with that
  file's OS path

#### Scenario: Edit launches the platform default without overrides

- **WHEN** neither the Helm setting, `VISUAL`, nor `EDITOR` supplies a program
  and `helm-cli edit <local-file>` runs on a supported platform
- **THEN** the command exits zero and the platform default is invoked with the
  file's OS path

#### Scenario: Edit refuses unsupported path

- **WHEN** `helm-cli edit` targets a path without `to_os_path` support
- **THEN** the command exits non-zero with a typed unsupported / action-hint
  message

#### Scenario: One-shot unsupported-platform hint names usable overrides

- **WHEN** `helm-cli edit` has no settings store, `VISUAL` and `EDITOR` are
  empty, and the current platform has no defined fallback
- **THEN** its actionable error names `VISUAL` and `EDITOR` but does not tell
  the operator to set the unavailable `tools.editor` setting
