## MODIFIED Requirements

### Requirement: Phase-2A command coverage
The registry SHALL contain every command needed to drive the phase, covering pane switching and swapping, enter/parent/root/refresh, open-in-other-pane, the drive menu, tab open/close/next/previous, per-pane history back/forward and the history list, hotlist, quick filter, sort, cursor movement, the palette entry point, and the full selection command set.

The registry SHALL additionally contain the file operation commands the operation engine backs: copy, move, rename in place, make directory, and permanent delete. Each SHALL carry a registered argument schema and be enumerable with its binding, exactly like every other command — a file operation is not a special case of dispatch.

The registry SHALL NOT contain a command that no engine implements. A registered id that dispatches to nothing is worse than an absent one, because a palette will offer it and a keymap will bind it.

The coverage bar is **drivability, not a checklist**: every piece of state a phase introduces MUST be reachable through some registered command. A cursor that no command can move, or a tab that no command can activate, fails this requirement even though the state itself exists — because `MVP-PLAN.md`'s Phase 2 exit criterion is that a Total Commander user can navigate blind.

#### Scenario: Navigation and selection commands are present
- **WHEN** the registry is enumerated
- **THEN** it contains ids for pane switch, enter, parent, root, refresh, new tab, close tab, history back, swap panes, quick filter, and every selection command

#### Scenario: Every introduced state is reachable by command
- **WHEN** the registry is enumerated
- **THEN** it contains a command that moves the cursor, a command that activates a different tab, and a command that changes the sort order, so no state introduced by this phase is unreachable

#### Scenario: File operation commands are present and dispatch to the engine
- **WHEN** the registry is enumerated
- **THEN** it contains file copy, move, rename, make-directory and permanent-delete commands, and dispatching each submits a job to the operation engine

#### Scenario: No file operation command lacks an implementation
- **WHEN** every registered command whose id names a file operation is dispatched against a workspace with an engine
- **THEN** each produces a job, and none returns an unimplemented or no-op result

#### Scenario: File operation commands validate their arguments like any other
- **WHEN** a file operation command is dispatched with arguments that do not fit its registered schema
- **THEN** it is refused with a typed error and no job is submitted

## ADDED Requirements

### Requirement: A trash command is absent until trash exists
No command SHALL be registered for deleting to trash while the platform layer implements no trash. Delete SHALL be available only as an explicitly permanent operation, named so that neither a palette entry nor a keymap binding can be mistaken for the recoverable one.

The command palette enumerates the registry verbatim (`Query::Commands`). A `file.trash` id that quietly performed a permanent delete would be discoverable, plausible, and wrong in the direction that destroys data.

#### Scenario: No trash command is discoverable
- **WHEN** the registry is enumerated and fuzzy-searched for trash
- **THEN** no command is offered, rather than one that permanently deletes

#### Scenario: Permanent delete says so in its identity
- **WHEN** the delete command's id and title are inspected
- **THEN** both state that the deletion is permanent
