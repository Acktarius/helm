## ADDED Requirements

### Requirement: edit opens the external editor headless
`helm-cli` SHALL expose an `edit` subcommand that opens the configured external
editor for a path through the same `file.edit` / platform launcher stack used
by the keymap (not a parallel code path). On success it MUST exit zero after
the editor process is started. When the editor is unset, the path is
non-local/archive, or the target is a directory, it MUST exit non-zero with an
actionable error on stderr.

#### Scenario: Edit launches for a local file
- **WHEN** an operator sets `EDITOR` (or `VISUAL`) to a program and runs
  `helm-cli edit <local-file>`
- **THEN** the command exits zero and the editor program is invoked with that
  file's OS path

#### Scenario: Edit refuses missing editor
- **WHEN** neither `VISUAL` nor `EDITOR` is set and `helm-cli edit` runs
- **THEN** the command exits non-zero and no process is spawned

#### Scenario: Edit refuses unsupported path
- **WHEN** `helm-cli edit` targets a path without `to_os_path` support
- **THEN** the command exits non-zero with a typed unsupported / action-hint
  message
