## ADDED Requirements

### Requirement: Terminal picker shows project places
The terminal Favorites & folders picker SHALL render the invoking pane's project results as a Project section headed with the project root folder name, with a Project marker, label, relative target and group on each row, from the same bounded core queries used by the desktop. Pending, invalid and disabled statuses SHALL render as one status line; invalid SHALL expose its diagnostics and the show-file action. Activation SHALL use the picker's existing destination modes and shared commands, and Add to favorites SHALL dispatch the shared command. The TUI SHALL NOT perform its own discovery or read project files.

#### Scenario: Terminal project navigation
- **WHEN** a PTY session inside a fixture project opens the picker, filters Project and activates a place
- **THEN** the pane lists the target folder and the rendered picker showed the project name, relative target and Project marker

#### Scenario: Invalid project in the terminal
- **WHEN** the invoking pane's project file is invalid
- **THEN** the picker shows one status line with a diagnostics view and all other sources remain usable
