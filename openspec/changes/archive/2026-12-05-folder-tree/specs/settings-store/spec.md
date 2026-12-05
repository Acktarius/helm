## ADDED Requirements

### Requirement: Folder tree layout is a typed UI setting
The settings store SHALL carry an optional `[ui] folder_tree` value of `off`, `shared` or `per_pane`, defaulting to `off` when absent. Any other value SHALL fail loading with an error that names the field and lists the allowed values. `tree.panel_cycle` SHALL write the next value through the typed settings command, so desktop, TUI and `helm-cli settings set ui.folder_tree <value>` share one store and one validation. The CLI SHALL report the value with `--json` and SHALL preview a change with `--dry-run` without writing. Frontends SHALL label the setting "Folder tree" with the choices "Off", "One tree for both panes" and "A tree beside each pane", and explain it as "Shows the folders of the current drive or connection beside the panes. Folders are read only when you open them."

#### Scenario: Cycle persists the layout
- **WHEN** `ui.folder_tree` is absent and `tree.panel_cycle` runs twice, then settings are reloaded
- **THEN** the reloaded value is `per_pane`

#### Scenario: Invalid value fails loudly
- **WHEN** `settings.toml` contains `[ui] folder_tree = "left"`
- **THEN** loading fails with an error naming `ui.folder_tree` and the allowed values `off`, `shared` and `per_pane`

#### Scenario: Dry run writes nothing
- **WHEN** `helm-cli settings set ui.folder_tree shared --dry-run --json` runs
- **THEN** the JSON shows the current and proposed values and the settings file is unchanged
