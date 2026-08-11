## MODIFIED Requirements

### Requirement: Typed settings query and update command

The frontend API SHALL expose `Query::Settings` returning the current
settings snapshot (`ui.theme`, `ui.first_run_seen`, `ui.pane_split_percent`) and a typed
`Command::UpdateSettings` whose fields are all optional — a field present in
the command is written, a field absent is left untouched. The transport
SHALL remain neutral (no Tauri- or CLI-specific shapes), and both variants
SHALL be covered by the API snapshot gate like every other variant.

One update command with optional fields, rather than a command per setting,
keeps the surface additive: a future setting is a new optional field, not a
new snapshot-guarded variant.

#### Scenario: Partial update touches only named fields

- **WHEN** settings are `theme = "system"`, `first_run_seen = false` and
  `UpdateSettings` arrives with only `first_run_seen = true`
- **THEN** a subsequent `Query::Settings` returns `theme = "system"`,
  `first_run_seen = true`

#### Scenario: Pane split crosses the transport as typed data

- **WHEN** `UpdateSettings` carries `pane_split_percent = 63` and a consumer re-queries Settings
- **THEN** the snapshot reports `63` as plain serializable data

#### Scenario: Invalid pane split is rejected

- **WHEN** `UpdateSettings` carries a pane split outside 25–75
- **THEN** the command fails with a typed error naming `ui.pane_split_percent` and writes no field

#### Scenario: Invalid theme value rejected

- **WHEN** `UpdateSettings` arrives with a theme outside
  `system | dark | light | night-helm`
- **THEN** the command fails with a typed error and the stored settings are
  unchanged

#### Scenario: Snapshots guard the new variants

- **WHEN** the API snapshot suite runs
- **THEN** `Query::Settings` and `Command::UpdateSettings` appear in it,
  so a silent shape change fails CI
