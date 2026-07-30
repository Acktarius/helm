## MODIFIED Requirements

### Requirement: The panel dispatches implemented file operations
The file panel SHALL dispatch copy, move, rename, make-directory, and permanent-delete commands through the shell bridge to the attached operation engine. The bridge MUST NOT retain the former structural refusal for file or job commands once the queue UI and engine are attached.

The reachable desktop bindings SHALL be F5 for copy, F6 for move, Shift+F6 for rename, F7 for make-directory, and Shift+Delete for permanent delete. Trash is not implemented, so F8 and Delete MUST remain unbound and MUST NOT alias permanent deletion.

#### Scenario: A write binding submits work
- **WHEN** a valid file-operation binding is pressed while the engine is attached
- **THEN** the registered command reaches the engine and submits a job whose state is visible through the queue UI

#### Scenario: Dispatch is no longer structurally refused
- **WHEN** a file operation command is dispatched through the shell's bridge while the engine is attached
- **THEN** the command reaches normal command validation and engine dispatch rather than a category-based refusal

#### Scenario: Trash-shaped bindings remain absent
- **WHEN** the desktop key bindings are inspected
- **THEN** Shift+Delete names permanent deletion, while F8 and Delete dispatch no delete command
