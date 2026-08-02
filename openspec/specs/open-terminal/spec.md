# open-terminal Specification

## Purpose
TBD - created by archiving change phase-6-dir-sizes-terminal. Update Purpose after archive.
## Requirements
### Requirement: Open terminal in the active pane directory
Helm SHALL provide a command `shell.open_terminal` that spawns a platform
terminal or shell with its working directory set to the active pane's current
directory when that directory has a local OS path via `VfsProvider::to_os_path`.
The spawn MUST NOT wait for the terminal process to exit.

#### Scenario: Local pane directory opens a terminal
- **WHEN** `shell.open_terminal` runs and the active tab path maps through
  `to_os_path`
- **THEN** the configured terminal program is started with that OS path as its
  working directory and the command succeeds without waiting for exit

#### Scenario: Non-local pane refuses with an action hint
- **WHEN** `shell.open_terminal` runs and `to_os_path` returns Unsupported
  (remote, archive, or FakeVfs without OS mapping)
- **THEN** the command fails with a typed error that includes an action hint
  directing the operator to use a local Location

### Requirement: Terminal program resolution
Helm SHALL resolve the terminal program from the `HELM_TERMINAL` environment
variable when set to a non-empty value, otherwise a documented platform default.
When no program can be resolved, the command SHALL fail with a typed
not-configured error naming `HELM_TERMINAL`.

#### Scenario: HELM_TERMINAL overrides the default
- **WHEN** `HELM_TERMINAL` is set to a non-empty program path and
  `shell.open_terminal` runs on a local directory
- **THEN** that program is the one launched

#### Scenario: Missing terminal configuration is typed
- **WHEN** neither `HELM_TERMINAL` nor a usable platform default is available
- **THEN** the command fails with a not-configured error mentioning
  `HELM_TERMINAL`

### Requirement: Injectable terminal launcher port
`helm-platform` SHALL expose an injectable `TerminalLauncher` port used by
`shell.open_terminal`, with a production OS implementation and a Fake that
records `(program, cwd)` launches for tests without spawning a real terminal.

#### Scenario: Fake records a successful launch
- **WHEN** a Fake terminal launcher is injected and `shell.open_terminal`
  succeeds
- **THEN** the Fake records the resolved program and the OS cwd used

