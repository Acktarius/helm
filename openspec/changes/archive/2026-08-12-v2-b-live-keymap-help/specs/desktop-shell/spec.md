## ADDED Requirements

### Requirement: Help participates in the shared overlay lifecycle
After successful `ui.help_open` execution, the desktop shell SHALL open Keyboard Help through the shared overlay router regardless of whether activation came from a chord, palette, or fn-bar menu. While Help is open, the shared suppression state MUST prevent workspace chords from reaching core while the search input continues to accept editable text. Escape and the visible Close control SHALL use one dismissal path and restore focus to the active pane's file list.

#### Scenario: F1 opens Help without a new dispatch path
- **WHEN** the active keymap resolves F1 to `ui.help_open` and the gateway executes it successfully
- **THEN** the shell opens Help through post-execute routing and no component bypasses the workspace gateway

#### Scenario: Search input does not feed workspace chords
- **WHEN** the Help search field is focused and the user types or presses a chord bound to a workspace command
- **THEN** the input receives editable text as appropriate and no workspace command is dispatched

#### Scenario: Keyboard dismissal restores pane focus
- **WHEN** Help opened from a focused pane and the user presses Escape
- **THEN** the dialog closes and focus returns to that pane's file list
