## ADDED Requirements

### Requirement: Global file undo is registered
The command registry SHALL contain stable no-argument command id `file.undo`
with a title that identifies global file-operation undo. Keymaps, palette,
desktop icon, TUI, and CLI SHALL invoke this registered command rather than a
frontend-local inverse.

#### Scenario: Undo is discoverable and invokable
- **WHEN** the registry is enumerated or searched for undo
- **THEN** `file.undo` is returned with its current binding and can be dispatched by id

### Requirement: Multi-rename undo remains a safe compatibility alias
`file.multi_rename.undo` SHALL remain registered for compatibility and SHALL
delegate to global undo only when the current slot belongs to a multi-rename
job. It MUST fail typed when another action owns the slot and MUST NOT undo
that unrelated action.

#### Scenario: Newer copy blocks legacy multi-rename alias
- **WHEN** a copy replaces a completed multi-rename in the global slot and `file.multi_rename.undo` is dispatched
- **THEN** the alias fails without submitting a reverse job for either action
