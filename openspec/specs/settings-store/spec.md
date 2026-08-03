# settings-store Specification

## Purpose
TBD - created by archiving change phase-7-ux-polish. Update Purpose after archive.
## Requirements
### Requirement: Settings persist in a versioned, human-readable store

Helm SHALL persist user settings in a typed TOML file named `settings.toml`
at the platform data directory (the same root `connections.toml` uses). The
file SHALL carry a top-level integer `version` (currently `1`) and a `[ui]`
section with `theme` (`"system" | "dark" | "light" | "night-helm"`) and
`first_run_seen` (boolean). The schema SHALL live next to the loader in
`helm-core`.

A file the user can read and hand-edit is the point; opaque formats are a
config-UI prerequisite failure.

#### Scenario: First run writes defaults on first save

- **WHEN** no `settings.toml` exists and a setting is updated
- **THEN** the file is created with `version = 1` and all fields present,
  the untouched fields at their defaults

#### Scenario: Round trip preserves values

- **WHEN** `ui.theme` is set to `night-helm` and `ui.first_run_seen` to
  `true`, saved, and loaded again
- **THEN** both values come back exactly

### Requirement: Load failures are loud and actionable; absence is not a failure

The loader SHALL treat a missing file as defaults. It SHALL fail fast with an
error naming the offending key or version when the file is malformed TOML,
has an unknown `version`, or has a field of the wrong type. Fields that are
absent SHALL take their defaults, so a newer schema version can add fields
without a migration.

#### Scenario: Missing file yields defaults

- **WHEN** `settings.toml` does not exist
- **THEN** loading succeeds with `ui.theme = "system"` and
  `ui.first_run_seen = false`

#### Scenario: Malformed file fails fast

- **WHEN** `settings.toml` contains invalid TOML
- **THEN** loading fails with an error that names the file and the parse
  problem, and no settings are silently reset

#### Scenario: Unknown version fails fast

- **WHEN** `settings.toml` declares `version = 99`
- **THEN** loading fails with an error stating the supported version

#### Scenario: Missing fields take defaults

- **WHEN** `settings.toml` declares `version = 1` and a `[ui]` section with
  only `theme = "dark"`
- **THEN** loading succeeds with `ui.first_run_seen = false`

### Requirement: Saves are atomic

Saving settings SHALL write to a temporary file and rename it over the
target, so a crash mid-save cannot leave a truncated `settings.toml`.

#### Scenario: Crash-safe save

- **WHEN** a save is interrupted
- **THEN** the previous complete file or the new complete file is on disk,
  never a partial one

### Requirement: Settings are drivable headless

Every settings read and write SHALL be possible through `helm-cli` without a
running desktop shell (P2). The CLI SHALL expose showing current settings and
setting individual fields.

#### Scenario: Set and read back via CLI

- **WHEN** `helm-cli` sets `ui.theme` to `night-helm` and then shows settings
- **THEN** the shown value is `night-helm` and the file on disk contains it

