## ADDED Requirements

### Requirement: helm-cli proves directory size via select.toggle_size
`helm-cli` SHALL be able to drive `select.toggle_size` against a local fixture
tree and observe the computed directory size through a listing query after the
background job completes.

#### Scenario: Workspace loop lands directory size in query window
- **WHEN** a workspace session opens a local directory containing a nested
  folder with known file sizes, places the cursor on that folder, and executes
  `select.toggle_size`
- **THEN** a subsequent window query reports the expected recursive size for
  that entry once computation finishes

### Requirement: helm-cli terminal opens a local directory
`helm-cli` SHALL provide a one-shot `terminal` (alias `open-terminal`)
subcommand and workspace `exec shell.open_terminal` that exercise the same
`TerminalLauncher` / `HELM_TERMINAL` / `to_os_path` stack as the F9 keymap.

#### Scenario: One-shot terminal records cwd via stub
- **WHEN** `helm-cli terminal` targets a local directory with `HELM_TERMINAL`
  pointing at a stub that records its working directory
- **THEN** the stub's record matches that directory and the command exits
  successfully

#### Scenario: Non-local terminal target is refused
- **WHEN** `helm-cli terminal` (or workspace `exec shell.open_terminal`) targets
  a path without `to_os_path` support
- **THEN** the command fails with a typed non-local error and does not spawn
