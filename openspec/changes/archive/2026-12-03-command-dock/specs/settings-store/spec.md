## ADDED Requirements

### Requirement: The shell for the command dock is a typed Tools setting
The settings store SHALL carry an optional `[tools] shell` string. Empty or
absent means automatic resolution (`HELM_SHELL`, then the platform default). The
value SHALL round-trip through the typed settings query and update command and
through `helm-cli settings`. Older settings files without the key SHALL load
unchanged.

#### Scenario: Shell setting round-trips
- **WHEN** `[tools] shell` is set to `cmd.exe` through the settings update command and the store is reloaded
- **THEN** the setting reads `cmd.exe`

### Requirement: Command dock visibility is a typed UI setting
The settings store SHALL carry an optional `[ui] command_dock` boolean, default
`true` when absent. `false` hides the dock row while `cmdline.*` UI entry
commands still reveal and focus it until focus leaves. A live run or a result
waiting to be inspected may expose compact run controls while the editor is
hidden. After the last such result is inspected and closed the idle dock
SHALL relinquish the row. The value SHALL
round-trip through the typed settings boundary.

#### Scenario: Hidden dock still focuses on demand
- **WHEN** `[ui] command_dock` is `false` and `cmdline.focus` runs
- **THEN** the dock is shown and focused, and it hides again once focus returns to a pane
