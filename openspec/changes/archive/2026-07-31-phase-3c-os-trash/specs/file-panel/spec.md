## MODIFIED Requirements

### Requirement: The panel dispatches implemented file operations
The file panel SHALL dispatch copy, move, rename, make-directory, permanent-delete, and trash commands through the shell bridge to the attached operation engine.

The reachable desktop bindings SHALL be F5 for copy, F6 for move, Shift+F6 for rename, F7 for make-directory, F8 and Delete for trash, and Shift+Delete for permanent delete.

#### Scenario: A write binding submits work
- **WHEN** a valid file-operation binding is pressed while the engine is attached
- **THEN** the registered command reaches the engine and submits a job whose state is visible through the queue UI

#### Scenario: Trash chords submit a trash job
- **WHEN** F8 or Delete is pressed with a valid selection while the engine is attached
- **THEN** `file.trash` submits a trash job rather than a permanent delete

#### Scenario: Permanent delete remains Shift+Delete
- **WHEN** Shift+Delete is pressed
- **THEN** `file.delete_permanent` is dispatched
