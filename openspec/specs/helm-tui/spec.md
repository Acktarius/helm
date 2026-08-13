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
`helm-tui` SHALL open an in-process `Workspace` rooted at a caller-supplied directory (defaulting to the working directory), attach one operation engine using the same queue-directory policy as the desktop shell (`HELM_QUEUE_DIR` or platform default), and own both panes without requiring a GUI toolkit. It SHALL render both panes at terminal widths of 80 columns or greater, render only the active pane below 80 columns, and preserve both panes' core state in either layout. When the terminal cannot form a useful content region, it SHALL render an actionable size message instead of issuing a zero-length window query or drawing overlapping controls.

#### Scenario: Binary starts against a fixture directory
- **WHEN** `helm-tui` is started at 80 columns or wider with a path to an existing directory
- **THEN** both panes show that directory's listing window and navigation commands are available

#### Scenario: Narrow terminal shows the complete active pane
- **WHEN** the terminal width falls below 80 columns
- **THEN** only the active pane is rendered, Tab switches the rendered pane, and neither pane loses its core-owned path, cursor, selection, or filter

#### Scenario: Minimum-size terminal fails safely
- **WHEN** the terminal is too small to form a non-zero listing viewport after required shell rows are reserved
- **THEN** the TUI shows a size message and sends no zero-length list-window query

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

### Requirement: The TUI edits the active pane quick filter live
The TUI SHALL open quick-filter editing only when the composed keymap resolves input to `ui.quick_filter_open`. Each accepted edit SHALL dispatch `Command::SetFilter` for the active tab and render a bounded core-owned window from the resulting filtered view. Enter SHALL close editing while keeping the last successful filter; Esc SHALL clear the filter through core and return focus to the rows. The frontend MUST NOT hold an authoritative filtered row list.

#### Scenario: Typing narrows the core-owned view
- **WHEN** the user presses Ctrl+F in the shipped terminal map and types a pattern matching a subset of names
- **THEN** the active tab's filter changes through core and the next bounded window contains only matching rows

#### Scenario: Enter keeps the filter
- **WHEN** a live filter has applied successfully and the user presses Enter
- **THEN** row focus returns and the active tab retains that filter

#### Scenario: Escape clears the filter
- **WHEN** quick-filter editing is open and the user presses Esc
- **THEN** core clears the active tab filter, row focus returns, and the unfiltered bounded view is rendered

#### Scenario: Rejected edit does not claim success
- **WHEN** core rejects a filter update
- **THEN** the prior core filter remains authoritative, the editor stays usable, and the typed error is visible

### Requirement: The TUI projects persisted themes into terminal roles
The TUI SHALL read the existing persisted `ui.theme` setting and map it to semantic terminal roles used by every shell component. System mode SHALL preserve terminal-controlled foreground and background colors. Explicit dark, light, and Night Helm modes SHALL use terminal-safe role mappings. Cursor, selection, warning, failure, success, and progress states MUST remain distinguishable without color alone. A theme load failure SHALL fall back to system roles without preventing browse.

#### Scenario: System theme preserves terminal colors
- **WHEN** `ui.theme` is `system`
- **THEN** the shell uses terminal-default foreground and background roles rather than forcing Helm surface colors

#### Scenario: Explicit theme changes semantic roles
- **WHEN** settings select dark, light, or Night Helm
- **THEN** the shell renders panes, filters, status, progress, and jobs from that theme's semantic terminal role map

#### Scenario: Monochrome output retains state meaning
- **WHEN** color output is unavailable or ignored
- **THEN** cursor, selection, warning, failure, success, and active progress remain distinct through markers, labels, borders, or modifiers

#### Scenario: Theme failure does not stop browse
- **WHEN** the settings/theme value cannot be loaded
- **THEN** the TUI falls back to system roles, keeps browse available, and reports an actionable error

### Requirement: The TUI exposes aggregate queue progress
The TUI SHALL render an always-visible progress strip derived from bounded `Query::Jobs` results, not from event payload detail. Awaiting-decision and failed outcomes SHALL take priority over ordinary active progress. Active jobs SHALL contribute to aggregate progress and terminal jobs SHALL NOT. Unknown totals SHALL render as indeterminate, and a missing engine SHALL render writes-unavailable with its reason.

#### Scenario: Active progress excludes completed jobs
- **WHEN** the queue contains one completed job and one running job
- **THEN** the strip derives progress only from the running job

#### Scenario: Parked work has priority
- **WHEN** one job awaits a conflict decision while another job runs
- **THEN** the strip identifies the waiting decision before ordinary aggregate progress

#### Scenario: Unknown total is honest
- **WHEN** active summaries have no meaningful aggregate denominator
- **THEN** the strip renders indeterminate progress rather than zero percent or complete

#### Scenario: Unavailable writes remain explicit
- **WHEN** no operation engine is attached
- **THEN** the strip says writes are unavailable and includes the queue attach reason when present

### Requirement: The TUI job panel keeps every job controllable and inspectable
The TUI SHALL open a full-screen job panel only after core key resolution returns `queue.panel_open`. The panel SHALL list bounded job summaries and expose only controls valid for each state: pause, ordinary resume, recovered resume, cancel, and conflict decisions. `ResumeRecovered` MUST be used only when the job reports `awaiting_resume`. Completed-with-errors and failed jobs SHALL expose bounded `Query::JobErrors` details for the selected job. All actions SHALL use existing frontend API commands and SHALL re-query the resulting job state.

#### Scenario: Running job pauses through the shared command path
- **WHEN** the user selects Pause for a running job
- **THEN** the TUI dispatches `PauseJob` for its opaque id and a later job query reports the resulting state

#### Scenario: Paused job resumes ordinarily
- **WHEN** the user selects Resume for a paused non-recovered job
- **THEN** the TUI dispatches `ResumeJob` rather than `ResumeRecovered`

#### Scenario: Recovered job uses recovered resume
- **WHEN** a queued job reports `awaiting_resume` and the user selects Resume
- **THEN** the TUI dispatches `ResumeRecovered` for that job

#### Scenario: Non-terminal job can be cancelled
- **WHEN** the selected job is cancellable and the user confirms Cancel
- **THEN** the TUI dispatches `CancelJob` and later renders the queried cancelled state

#### Scenario: Parked conflict remains resolvable
- **WHEN** the selected job is `AwaitingDecision`
- **THEN** the panel offers Skip, Overwrite, Rename, and Fail through the ordinary conflict-resolution command path

#### Scenario: Failure details are bounded and lazy
- **WHEN** the user opens error details for a failed or completed-with-errors job
- **THEN** the TUI requests an explicit bounded `JobErrors` window only for that selected job

### Requirement: Job events invalidate TUI job queries
The TUI SHALL treat `JobUpdated` as invalidation of `Query::Jobs` and the affected `Query::Job`; it SHALL refresh `Query::JobErrors` only while those errors are visible. It MUST NOT derive progress, conflict content, errors, or terminal state solely from an event, and MUST NOT refresh file listings solely because a job event arrived.

#### Scenario: Job update refreshes queried state
- **WHEN** `JobUpdated` identifies a job whose progress or state changed
- **THEN** the TUI re-queries queue/job state and renders the query result

#### Scenario: Missed event is recoverable
- **WHEN** one or more job events are missed and the TUI later queries jobs
- **THEN** the current strip and panel state are reconstructed without lost required state

#### Scenario: Job event does not invalidate listings
- **WHEN** `JobUpdated` arrives without a listing event
- **THEN** job queries refresh and no list-window query is triggered solely by that event

### Requirement: The real TUI binary proves the shell workflow
The change SHALL include an executable pseudo-terminal product loop through the release-shaped `helm-tui` binary. The loop SHALL drive browse, live filter, queued copy, F2 job-panel access, and at least one job control or conflict decision through production input and dispatch paths. It SHALL assert filtered render state, queried job transitions, and final filesystem bytes so a no-op handler cannot pass.

#### Scenario: Product loop proves domain effects
- **WHEN** the V2-c shell acceptance loop runs against isolated fixture, queue, and settings paths
- **THEN** the real binary filters visible rows, performs and controls or resolves queued work, and leaves the expected destination bytes with a matching terminal job state
