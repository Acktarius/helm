## ADDED Requirements

### Requirement: Command dock commands are registered
The registry SHALL register, under stable ids, `cmdline.focus` (UI entry: focus
the dock), `cmdline.recall_previous` (UI entry: focus the dock with the previous
history line), `cmdline.history_open` (UI entry: open the history popover),
`cmdline.insert_name`, `cmdline.insert_path` and `cmdline.insert_dir` (UI entry:
focus the dock and insert core-produced text), `cmdline.run` (args: pane, line,
confirm), `cmdline.run_in_terminal` (args: pane, line, confirm), `cmdline.stop`
(args: run id), `cmdline.history_forget` (args: line) and
`cmdline.history_clear`. Commands that need a typed line SHALL be marked as not
runnable from the palette without arguments. UI entry commands SHALL appear in
the palette with their bindings.

#### Scenario: Palette lists the dock entry points
- **WHEN** the registry is enumerated for the palette
- **THEN** it contains `cmdline.focus`, `cmdline.insert_name`, `cmdline.insert_path`, `cmdline.insert_dir` and `cmdline.history_clear` with their current bindings, and `cmdline.run` is marked as needing arguments

#### Scenario: Run validates its arguments
- **WHEN** `cmdline.run` is executed with a missing line argument
- **THEN** argument validation fails with a typed error and nothing runs
