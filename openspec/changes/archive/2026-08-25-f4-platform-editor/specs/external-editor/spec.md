## MODIFIED Requirements

### Requirement: External editor is resolved from the environment

Helm SHALL resolve the external editor command from the configured editor
setting when that setting is present and non-empty, otherwise from the process
environment preferring non-empty `VISUAL` over non-empty `EDITOR`, and
otherwise from the supported-platform default. The defaults SHALL be
`notepad.exe` on Windows, `open -e` on macOS, and `xdg-open` on Linux.
An unsupported platform with no setting or environment editor MUST fail with a
typed `EditorNotConfigured` (or equivalent) error naming the available
overrides. Helm MUST NOT open an internal editor in this capability.

The configured setting takes precedence because it is the most specific user
choice. Environment editors preserve machine-wide preferences. The platform
fallback makes a fresh install useful without configuration.

#### Scenario: The configured editor wins over the environment and platform

- **WHEN** the editor setting is set to a program, `VISUAL` and `EDITOR` are
  set to different programs, and `file.edit` succeeds for a local file
- **THEN** the launcher is invoked with the configured program

#### Scenario: VISUAL wins over EDITOR and platform

- **WHEN** the editor setting is empty or absent, both `VISUAL` and `EDITOR`
  are set to non-empty distinct programs, and `file.edit` succeeds for a local
  file
- **THEN** the launcher is invoked with the `VISUAL` program

#### Scenario: EDITOR is used when VISUAL is missing

- **WHEN** the editor setting is empty or absent, `VISUAL` is unset or empty,
  and `EDITOR` is set
- **THEN** the launcher is invoked with the `EDITOR` program

#### Scenario: Empty overrides use the platform default

- **WHEN** the editor setting is empty or absent, `VISUAL` and `EDITOR` are
  unset or empty, and `file.edit` runs on a supported platform
- **THEN** the launcher receives that platform's default command and the file
  path as separate process arguments

#### Scenario: Unsupported platform without overrides is typed failure

- **WHEN** the setting and environment editors are empty and the current
  platform has no defined fallback
- **THEN** `file.edit` fails with a typed not-configured error and no process
  is spawned
