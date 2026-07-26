# command-registry Specification

## Purpose
TBD - created by archiving change phase-2a-core-ui-state. Update Purpose after archive.
## Requirements
### Requirement: Commands are registered under stable string ids
`helm-core` SHALL provide a command registry mapping a stable string id (for example `nav.parent`, `panel.switch`) to a human-readable title, a category, a typed argument schema, and a default key binding. Every user-invokable behavior in this change MUST be reachable only through a registered command, so keymaps, the palette, and the API all invoke one registry.

#### Scenario: Registered command is invokable by id
- **WHEN** a registered command id is dispatched with valid arguments
- **THEN** the command executes and its effect is observable in workspace state

#### Scenario: Unknown id is a typed error
- **WHEN** an unregistered command id is dispatched
- **THEN** a typed error naming the unknown id is returned and no state changes

### Requirement: Arguments are validated against the registered schema
Command arguments SHALL be carried as structured data and validated against the command's registered argument schema before the handler runs. A command registered as taking no arguments MUST reject a call carrying arguments.

#### Scenario: Malformed arguments are rejected
- **WHEN** a command is dispatched with an argument of the wrong type
- **THEN** a typed validation error is returned and the handler does not run

#### Scenario: Valid arguments reach the handler
- **WHEN** a command taking a pattern argument is dispatched with a valid string
- **THEN** the handler receives that pattern

### Requirement: Registry is enumerable with current bindings
The registry SHALL expose an enumeration of every command with its id, title, category, and the key binding currently resolving to it. The enumeration is bounded by registry size, which is a property of the build rather than of user data.

#### Scenario: Enumeration reports bindings
- **WHEN** the registry is enumerated
- **THEN** each entry reports the chord currently bound to that command, or none when unbound

### Requirement: Fuzzy matching backs the command palette
The registry SHALL provide fuzzy matching over command titles and ids, returning ranked results. This is the palette's search backend; palette presentation is out of scope for this capability.

#### Scenario: Fuzzy query ranks matches
- **WHEN** the registry is queried with a subsequence of a command's title
- **THEN** that command appears in the ranked results

#### Scenario: Non-matching query returns nothing
- **WHEN** the registry is queried with a string matching no command
- **THEN** an empty result set is returned rather than an error

### Requirement: Phase-2A command coverage
The registry SHALL contain every command needed to drive the phase, covering pane switching and swapping, enter/parent/root/refresh, open-in-other-pane, the drive menu, tab open/close/next/previous, per-pane history back/forward and the history list, hotlist, quick filter, sort, cursor movement, the palette entry point, and the full selection command set. File operation commands (copy, move, delete, rename, mkdir) are out of scope for this change and MUST NOT be registered.

The coverage bar is **drivability, not a checklist**: every piece of state this phase introduces MUST be reachable through some registered command. A cursor that no command can move, or a tab that no command can activate, fails this requirement even though the state itself exists — because `MVP-PLAN.md`'s Phase 2 exit criterion is that a Total Commander user can navigate blind.

#### Scenario: Navigation and selection commands are present
- **WHEN** the registry is enumerated
- **THEN** it contains ids for pane switch, enter, parent, root, refresh, new tab, close tab, history back, swap panes, quick filter, and every selection command in this phase

#### Scenario: Every introduced state is reachable by command
- **WHEN** the registry is enumerated
- **THEN** it contains a command that moves the cursor, a command that activates a different tab, and a command that changes the sort order, so no state introduced by this phase is unreachable

#### Scenario: File operations are absent
- **WHEN** the registry is enumerated
- **THEN** no file copy, move, delete, or mkdir command is present

