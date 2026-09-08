## MODIFIED Requirements

### Requirement: Help participates in the shared overlay lifecycle
After successful `ui.help_open` execution, the desktop shell SHALL open Keyboard
Help through the shared overlay router regardless of chord, palette or toolbar
activation. While Help is open and during transitions to/from Settings, shared
suppression SHALL prevent workspace chords from reaching core while editable
inputs accept text. Escape, X and Done SHALL use one dismissal path. Dismissal
SHALL restore the connected originating control, use the Settings trigger for
menu-originated Help, and otherwise fall back to the captured pane's file list
or the existing active-pane fallback if the origin disappeared. Help and Settings
SHALL NOT be simultaneously modal. Pane identity, cursor, selection, scroll and
ongoing operations SHALL survive these transitions.

#### Scenario: F1 opens Help without a new dispatch path
- **WHEN** the active keymap resolves F1 to `ui.help_open` and the gateway executes it successfully
- **THEN** the shell opens Help through post-execute routing and no component bypasses the gateway

#### Scenario: Search input does not feed workspace chords
- **WHEN** Help search is focused and the user types or presses a workspace-bound chord
- **THEN** the input receives editable text as appropriate and no workspace command dispatches

#### Scenario: Keyboard dismissal restores pane focus
- **WHEN** Help opened from a focused pane and the user presses Escape
- **THEN** Help closes and focus returns to that pane's file list

#### Scenario: Menu-originated Help restores a surviving control
- **WHEN** Help was opened from Settings and is dismissed
- **THEN** focus returns to the Settings trigger rather than a removed popover row

#### Scenario: Handoff does not expose the workspace
- **WHEN** the user transitions between Help and Keymap
- **THEN** only one modal is open, workspace suppression stays active and pane state remains unchanged
