# desktop-overlays Specification

## Purpose

Desktop discoverability chrome: command palette, hotlist picker, and history
list overlays over core queries/commands (no second source of truth).
## Requirements
### Requirement: Command palette overlay

The desktop shell SHALL provide a command palette overlay opened when
`palette.open` executes successfully. The overlay MUST list commands from
`Query::Commands` (including current bindings), support fuzzy filtering by
title/id, execute the selected command through the normal execute path, and
dismiss on Escape or explicit cancel without executing. Workspace chords
MUST NOT reach the workspace while the palette owns focus.

#### Scenario: Ctrl+P opens the palette

- **WHEN** the user completes the chord bound to `palette.open`
- **THEN** the palette overlay is visible and focused

#### Scenario: Selecting a command executes it

- **WHEN** the user confirms a command in the palette
- **THEN** that command is executed through the shell's normal execute path
  and the palette dismisses

#### Scenario: Escape dismisses without executing

- **WHEN** the palette is open and the user presses Escape
- **THEN** the palette closes and no palette-initiated execute runs

### Requirement: Hotlist picker overlay

The desktop shell SHALL provide a hotlist overlay that lists persisted entries from `Query::Hotlist`, allows navigating to a chosen entry via `hotlist.go`, and offers adding the active tab's path via `hotlist.add`. When `hotlist.go` requires a name argument (including after `Ctrl+D`), the shell MUST open this picker instead of the generic name prompt. Workspace chords MUST NOT reach the workspace while the hotlist overlay owns focus. An entry added successfully MUST remain present after the native desktop process is stopped and restarted against the same hotlist store.

#### Scenario: Ctrl+D opens the hotlist picker

- **WHEN** the user completes the chord bound to `hotlist.go` without a name
- **THEN** the hotlist overlay is visible (not the generic name prompt)

#### Scenario: Add current then go

- **WHEN** the user adds the current directory from the hotlist overlay and then selects that entry
- **THEN** the active tab navigates to that path via `hotlist.go`

#### Scenario: Added entry survives desktop restart

- **WHEN** the user adds the current directory, stops the desktop, restarts it with the same hotlist store, and opens the picker
- **THEN** the entry is still listed with the same name and path and selecting it navigates the active pane there

### Requirement: History list overlay

The desktop shell SHALL provide a history overlay opened when
`nav.history_list` executes successfully. The overlay MUST show the active
tab's back and forward directory stacks from the history query, let the user
navigate to a chosen path, and dismiss on Escape. Workspace chords MUST NOT
reach the workspace while the history overlay owns focus.

#### Scenario: Alt+Down opens history

- **WHEN** the user completes the chord bound to `nav.history_list`
- **THEN** the history overlay is visible with the active tab's stacks

#### Scenario: Picking a history entry navigates

- **WHEN** the user confirms a path in the history overlay
- **THEN** the active tab navigates to that path and the overlay dismisses

### Requirement: Locations drive menu overlay

The desktop shell SHALL provide a locations overlay opened when `panel.drive_menu` executes successfully. The overlay MUST list locations from `Query::Locations`, show each mounted location's kind-specific provider glyph, and show known capacity as both an `available free of total` label and a used-space bar. Unknown capacity MUST remain explicit and MUST NOT render a misleading zero-percent or complete bar. The user can confirm a location into the overlay's target pane via `locations.open` and dismiss on Escape or cancel without navigating. Workspace chords MUST NOT reach the workspace while the locations overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane

- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** the locations overlay is visible and focused for the left pane

#### Scenario: Known capacity renders text and bar

- **WHEN** a location has known total and available bytes
- **THEN** its row shows the provider glyph, human-readable available/total text, and a bar filled by used divided by total

#### Scenario: Unknown capacity is not fabricated

- **WHEN** a location has no capacity data
- **THEN** its row says space is unknown and renders no determinate used-space fill

#### Scenario: Confirming a location navigates the target pane

- **WHEN** the user confirms a location in the overlay
- **THEN** `locations.open` runs with that location id and the overlay's target pane, and the overlay dismisses

#### Scenario: Escape dismisses without navigating

- **WHEN** the locations overlay is open and the user presses Escape
- **THEN** the overlay closes and no `locations.open` runs

### Requirement: Config UI overlay

The desktop shell SHALL carry a Config UI overlay alongside the palette, hotlist, history and
locations overlays, honouring the same contract they do: a native modal dialog, dismissal through
the shared close path, and chord suppression while it owns focus.

Chord suppression is named in one shared helper rather than an early return per overlay,
specifically so a missing entry is visible without a DOM. The Config UI SHALL be listed there like
every other overlay.

#### Scenario: The overlay is dismissable by the shared path

- **WHEN** the Config UI overlay is dismissed
- **THEN** it closes through the same dismissal path the other shell overlays use

#### Scenario: Chord suppression names the Config UI

- **WHEN** the shared chord-suppression state reports whether workspace chords must be withheld
- **THEN** an open Config UI is one of the states that withholds them

#### Scenario: Chord capture is not chord resolution

- **WHEN** the Config UI is capturing a chord for a rebind
- **THEN** the captured key event is transcribed without being fed to the chord resolver, so no
  pending-prefix state is created and no command executes

