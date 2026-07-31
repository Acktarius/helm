## MODIFIED Requirements

### Requirement: Phase-2A command coverage
The registry SHALL contain every command needed to drive the phase, covering pane switching and swapping, enter/parent/root/refresh, open-in-other-pane, the drive menu, tab open/close/next/previous, per-pane history back/forward and the history list, hotlist, quick filter, sort, cursor movement, the palette entry point, and the full selection command set.

The registry SHALL additionally contain the file operation commands the operation engine backs: copy, move, rename in place, make directory, create file, trash, and permanent delete. Each SHALL carry a registered argument schema and be enumerable with its binding, exactly like every other command — a file operation is not a special case of dispatch.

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
- **THEN** it contains file copy, move, rename, make-directory, create-file, trash, and permanent-delete commands, and dispatching each submits a job to the operation engine

#### Scenario: No file operation command lacks an implementation
- **WHEN** every registered command whose id names a file operation is dispatched against a workspace with an engine
- **THEN** each produces a job, and none returns an unimplemented or no-op result

#### Scenario: File operation commands validate their arguments like any other
- **WHEN** a file operation command is dispatched with arguments that do not fit its registered schema
- **THEN** it is refused with a typed error and no job is submitted

## ADDED Requirements

### Requirement: Create file is a registered empty-file command
The command registry SHALL contain a stable `file.create` command that submits a create-file job for a caller-supplied name relative to the active pane path. Its argument schema MUST require a non-empty name.

#### Scenario: Create is discoverable
- **WHEN** the registry is enumerated and searched for create
- **THEN** `file.create` is offered

#### Scenario: Missing name is rejected
- **WHEN** `file.create` is dispatched without a name
- **THEN** argument validation returns a typed error and no job is submitted
