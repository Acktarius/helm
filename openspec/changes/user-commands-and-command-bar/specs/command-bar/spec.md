## Purpose

Provides an optional Total Commander-style bottom command line with active-pane filename/path insertion (`Ctrl+Enter` / `Ctrl+Shift+Enter`), bounded command history, and active-directory execution.

## ADDED Requirements

### Requirement: Optional command bar supports filename insertion, history, and local execution
Helm SHALL support an optional bottom command bar controlled by `ui.command_bar_visible` (default `false`) and toggleable via `ui.command_bar_toggle`. When visible, `command_bar.insert_name` (`Ctrl+Enter` in pane scope) and `command_bar.insert_path` (`Ctrl+Shift+Enter` in pane scope) SHALL append the cursor entry's name or full OS path (quoted only for command-bar token separation) to the command bar draft. Submitting a command line SHALL execute in the active pane's local OS directory via the injectable process/terminal launcher, retain a bounded history (last 100 unique commands), and refuse non-local active directories with a typed error.

#### Scenario: Ctrl+Enter inserts cursor filename into visible command bar
- **WHEN** the command bar is visible, the cursor is on `report final.pdf`, and `command_bar.insert_name` runs
- **THEN** the command bar draft appends `"report final.pdf" ` without mutating any files

#### Scenario: Submitting command bar on a remote SFTP pane is refused
- **WHEN** the active pane is an SFTP directory and a command bar line is submitted
- **THEN** Helm refuses with a typed local-directory-required error and spawns no process
