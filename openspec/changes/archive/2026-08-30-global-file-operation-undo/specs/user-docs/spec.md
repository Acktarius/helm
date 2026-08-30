## ADDED Requirements

### Requirement: User docs explain global undo and its limits
The user guide, keybinding reference, TC migration table, and running guide SHALL
document `Ctrl+Z` / `file.undo` as one global undo step. They SHALL list
the supported operation classes, state that focus/pane does not select the
action, and explain busy, stale/collision, unsupported-provider, replaced,
and spent states in plain language.

#### Scenario: Permanent delete is not advertised as recoverable
- **WHEN** a user reads the file-operation and undo documentation
- **THEN** Shift+Delete remains described as permanent and excluded from global undo

#### Scenario: Icon placement is documented consistently
- **WHEN** a user reads the desktop controls section
- **THEN** it identifies the undo arrow beside global queue progress and gives the same `Ctrl+Z` shortcut shown by the live UI
