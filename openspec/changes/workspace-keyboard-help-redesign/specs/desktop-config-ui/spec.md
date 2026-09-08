## ADDED Requirements

### Requirement: Help customization opens the exact Keymap context
Customize shortcuts in Help SHALL close Help and open Settings in Keymap through
the existing shared overlay owner. Customize this shortcut in command details
SHALL additionally pass its stable command ID, select and scroll to that exact
command after the live registry loads, and keep existing keymap editing controls.
A missing target SHALL show Command no longer available and disable target
editing rather than silently selecting another command. Help-originated visits
SHALL expose Back to Keyboard Help. Other Settings visits SHALL NOT show this
contextual return action.

#### Scenario: Exact-command handoff
- **WHEN** Customize this shortcut is activated for panel.swap
- **THEN** Settings opens Keymap with panel.swap selected and its current bindings and actions visible

#### Scenario: Missing target is reported
- **WHEN** the requested command ID is absent after Keymap loads
- **THEN** its actions are disabled, the missing-command state is shown and Back to Keyboard Help remains available

#### Scenario: Ordinary Settings has no stale return link
- **WHEN** Settings opens independently of a Help handoff
- **THEN** it contains no Back to Keyboard Help action from a previous visit

### Requirement: Returning from Keymap preserves Help intent and fresh bindings
The shell SHALL retain Help query, category and Without shortcuts during a
contextual Keymap visit. Back to Keyboard Help SHALL follow existing settings
write/dismiss rules, wait for pending writes rather than discard them, close
Settings and request a fresh complete Help registry. Focus SHALL return to the
originating disclosure if visible, otherwise search. Existing capture, refusal,
displacement reporting, unbind/reset/preset and persistence behavior SHALL remain
unchanged. Done from Settings SHALL end the contextual visit and restore the
workspace origin. A later independent Help opening SHALL start with empty query,
All commands and Without shortcuts off.

#### Scenario: Rebind and return refreshes the reference
- **WHEN** a user changes a binding in the contextual Keymap visit and chooses Back
- **THEN** Help retains its filters and shows the acknowledged current binding from a fresh query

#### Scenario: Back waits for a pending write
- **WHEN** Back is activated while Keymap persistence is in progress
- **THEN** the write is not discarded and any failure remains visible under the existing settings lifecycle

#### Scenario: Done ends the contextual visit
- **WHEN** the user chooses Done in Settings and later opens Help independently
- **THEN** the workspace regained origin focus and the new Help visit uses its initial filters
