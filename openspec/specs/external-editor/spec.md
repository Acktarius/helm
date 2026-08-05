# external-editor Specification

## Purpose
TBD - created by archiving change phase-6-external-editor. Update Purpose after archive.
## Requirements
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

### Requirement: Local OS paths open in a detached external process
When the target VPath has an OS path via `VfsProvider::to_os_path`, Helm SHALL
spawn the resolved editor as a detached child with that OS path as an
argument and MUST NOT block waiting for the editor to exit. Success means the
process was started.

#### Scenario: Local file launches editor
- **WHEN** `file.edit` targets a file on a LocalProvider path and an editor
  is configured
- **THEN** the platform launcher is called with the editor program and the
  file's OS path, and the command completes without waiting for editor exit

### Requirement: Non-local and directory targets are refused
Helm SHALL refuse external-editor open when `to_os_path` returns Unsupported
(remote, archive, or other non-OS mapping): it MUST fail with a typed
unsupported error that includes an action hint (for example: use a local path
or copy the file out). Directories MUST be refused without spawning. Helm MUST
NOT silently temp-materialize remote or archive content in this change.

#### Scenario: Remote or archive path is unsupported
- **WHEN** `file.edit` targets a path whose provider does not support
  `to_os_path`
- **THEN** the command fails with a typed unsupported error including an
  action hint and no process is spawned

#### Scenario: Directory is refused
- **WHEN** `file.edit` targets a directory with a local OS path
- **THEN** the command fails with a typed error and no process is spawned

### Requirement: Platform editor launcher is injectable
`helm-platform` SHALL expose an injectable editor-launch port with a
production OS implementation and a Fake that records invocations for tests.
Core and CLI production paths MUST go through this port rather than calling
`std::process` directly.

#### Scenario: Fake records launch
- **WHEN** tests inject FakeEditor and dispatch a successful `file.edit`
- **THEN** the Fake records the editor program and file OS path

### Requirement: file.edit is the sole entry for external edit
External editor open MUST be reachable through the registered `file.edit`
command (optional path argument; default active-pane cursor file) so keymap,
palette, and API share one path.

#### Scenario: Cursor default
- **WHEN** `file.edit` is dispatched with empty/omitted path and the active
  cursor is a local file
- **THEN** that cursor file is opened in the external editor

