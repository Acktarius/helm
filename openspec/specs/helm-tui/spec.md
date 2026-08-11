## Purpose

`helm-tui` is the second shipping frontend: a ratatui terminal UI that drives the
same in-process core (`Workspace`, command registry, operation engine) as the
desktop shell, proving the headless architecture on a surface with no GUI
toolkit. These requirements cover how it opens a workspace, renders core-owned
windows, dispatches keys through the layered keymap, and surfaces the interactive
prompts (names, conflicts, permanent-delete confirmation) that core refuses to
bypass.

## Requirements

### Requirement: helm-tui opens a dual-pane workspace in-process
`helm-tui` SHALL open an in-process `Workspace` rooted at a caller-supplied directory (defaulting to the working directory), attach one operation engine using the same queue-directory policy as the desktop shell (`HELM_QUEUE_DIR` or platform default), and render both panes without requiring a GUI toolkit.

#### Scenario: Binary starts against a fixture directory
- **WHEN** `helm-tui` is started with a path to an existing directory
- **THEN** both panes show that directory's listing window and navigation commands are available

#### Scenario: Queue attach failure does not crash browse
- **WHEN** the queue directory cannot be prepared or attached
- **THEN** the TUI still shows listings and reports that writes are unavailable rather than exiting

### Requirement: The TUI renders windows from core, not a local listing cache
Pane rows SHALL come from core window queries (bounded offset/len). Cursor and selection marks SHALL reflect core state. The TUI MUST NOT hold an authoritative full-directory row list in the frontend.

#### Scenario: Cursor move updates the highlight from core
- **WHEN** the user moves the cursor with a bound navigation key
- **THEN** the highlighted row matches core's cursor after the command

### Requirement: Terminal keys dispatch through the layered keymap
Input SHALL be resolved through the default keymap layered with the terminal variant. Executed commands SHALL go through the workspace command registry / engine path used by other frontends.

#### Scenario: F5 submits a copy job when the engine is attached
- **WHEN** F5 is pressed with a selection and a writable engine
- **THEN** a copy job is submitted and becomes observable in job state

### Requirement: Name prompt and conflict banner
Commands that require a name SHALL open a bottom input line before dispatch. Jobs awaiting conflict decisions SHALL surface a banner (or equivalent) that can dispatch resolve commands without leaving the TUI.

#### Scenario: F7 prompts then mkdir
- **WHEN** F7 is pressed and the user enters a non-empty name
- **THEN** `file.mkdir` is dispatched with that name

#### Scenario: Parked conflict can be resolved from the banner
- **WHEN** a job is `AwaitingDecision`
- **THEN** the TUI offers resolve actions that call the ordinary conflict-resolution command path

### Requirement: Permanent delete asks for confirmation in-app
An unconfirmed `file.delete_permanent` refused by core with `ConfirmationRequired` SHALL park behind a y/n prompt naming the target. `y` SHALL re-issue the same command id with `{"confirmed": true}`; `n`/`Esc` SHALL cancel with nothing deleted. No chord SHALL ever carry `{"confirmed": true}`.

#### Scenario: Shift+Delete prompts, y deletes
- **WHEN** Shift+Delete is pressed at the shipped default (`confirm_permanent_delete = true`) and the user answers `y`
- **THEN** the cursor target is permanently deleted via a confirmed re-dispatch of `file.delete_permanent`

#### Scenario: Shift+Delete prompts, n cancels
- **WHEN** Shift+Delete is pressed and the user answers `n` or `Esc`
- **THEN** the prompt closes and the target file still exists
