## ADDED Requirements

### Requirement: The TUI job panel has a stable registered entry point
The command registry SHALL contain a stable no-argument `queue.panel_open` command with a human-readable title and category. Dispatching it SHALL succeed as a UI entry-point no-op so a frontend can open its local job panel after ordinary key resolution; it MUST NOT submit, control, or mutate a job itself. The command SHALL be enumerable with every currently composed binding.

#### Scenario: Job-panel entry point is enumerable
- **WHEN** the command registry is enumerated with the terminal keymap active
- **THEN** `queue.panel_open` appears with its title, no-argument schema, and F2 binding

#### Scenario: Dispatch succeeds without changing queue state
- **WHEN** `queue.panel_open` is dispatched against a live workspace
- **THEN** it does not return `CommandNotWired` and no job is submitted, controlled, or resolved

#### Scenario: Entry point rejects arguments
- **WHEN** `queue.panel_open` is dispatched with a non-null argument payload
- **THEN** argument validation returns a typed error and queue state does not change
