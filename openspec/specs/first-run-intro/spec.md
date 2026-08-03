# first-run-intro Specification

## Purpose
TBD - created by archiving change phase-7-ux-polish. Update Purpose after archive.
## Requirements
### Requirement: First-run keymap intro

On startup with `ui.first_run_seen = false`, the desktop frontend SHALL
present a dismissible overlay introducing the keymap. The overlay SHALL be a
native `<dialog>`, and its content SHALL be built from live
`Query::Commands` data — command titles and their currently-loaded bindings,
grouped by category — so the intro can never drift from the real keymap.

Rendering from the registry is the difference between an intro and a lie:
a static screenshot of bindings is stale the day a binding changes.

#### Scenario: Shown on first run only

- **WHEN** the desktop starts with `first_run_seen = false`
- **THEN** the intro overlay is presented; on subsequent starts with
  `first_run_seen = true` it is not

#### Scenario: Content comes from the live registry

- **WHEN** the intro renders
- **THEN** every binding it shows came from `Query::Commands` in that
  session, grouped by command category, with function-key commands prominent

### Requirement: Dismissal is persisted through the settings store

Dismissing the intro — by Esc, Enter, or its dismiss button — SHALL set
`ui.first_run_seen = true` via the settings update command, and SHALL NOT
dispatch any file command as a side effect.

#### Scenario: Esc dismisses and persists

- **WHEN** the user presses Esc with the intro open
- **THEN** the overlay closes and `first_run_seen` is `true` in
  `settings.toml`

#### Scenario: Dismissal never leaks a chord

- **WHEN** the intro is open and the user presses any key
- **THEN** no keymap command is dispatched to the workspace

