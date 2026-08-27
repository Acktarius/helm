# settings-store delta — confirm-trash-delete

## MODIFIED Requirements

### Requirement: Settings persist in a versioned, human-readable store

Helm SHALL persist user settings in a typed TOML file named `settings.toml`
at the platform data directory (the same root `connections.toml` uses). The
file SHALL carry a top-level integer `version` (currently `1`) and the
following sections. The schema SHALL live next to the loader in `helm-core`.

- `[ui]` — `theme` (`"system" | "dark" | "light" | "night-helm"`) and
  `first_run_seen` (boolean), and `pane_split_percent` (integer 25–75, default `50`).
- `[keymap]` — `preset` (`"helm-default" | "vanilla-tc"`).
- `[tools]` — `editor` (string; empty means automatic resolution through
  `VISUAL`, `EDITOR`, then the supported-platform default).
- `[viewer]` — `default_mode` (`"auto" | "text" | "hex"`). The set is
  deliberately narrower than the viewer's own mode enum: image is a detection
  outcome, not a preference a user can sensibly default every file to.
- `[panel]` — `show_hidden` (boolean), `sort_key`, and `sort_direction`.
- `[safety]` — `confirm_permanent_delete` (boolean, default `true`) and
  `confirm_trash` (boolean, default `true`).

The version SHALL remain `1`: every field above is optional and defaulted, so
these are additions rather than a migration.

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

#### Scenario: Pane split round trips and validates

- **WHEN** `ui.pane_split_percent` is saved as `63` and loaded again
- **THEN** it returns as `63`; values below `25` or above `75` are rejected without writing

#### Scenario: New sections round trip

- **WHEN** a value is set in each of `[keymap]`, `[tools]`, `[viewer]`,
  `[panel]`, and `[safety]` (both safety booleans), saved, and loaded again
- **THEN** every value comes back exactly

#### Scenario: A pre-existing v1 file keeps loading

- **WHEN** a `settings.toml` written before this change — `version = 1` with
  only a `[ui]` section, or with a `[safety]` section lacking
  `confirm_trash` — is loaded
- **THEN** loading succeeds, the present values are preserved, and every new
  field takes its default (`confirm_trash` loads as `true`)

#### Scenario: An out-of-set value earns a typed refusal

- **WHEN** a field whose values are an enumerated set is given a value outside
  that set
- **THEN** loading or updating fails with an error naming the offending key,
  and no field of that update is written

#### Scenario: Empty editor remains a valid stored default

- **WHEN** `tools.editor` is absent or stored as an empty string
- **THEN** settings loading succeeds without rewriting the value and
  `file.edit` performs automatic editor resolution
