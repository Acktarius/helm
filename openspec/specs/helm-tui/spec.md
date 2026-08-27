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

### Requirement: The TUI presents the core viewer as a bounded full-screen surface
The TUI SHALL enter a full-screen viewer only after the composed keymap resolves input to `view.open` and that command succeeds. It SHALL render text and hex from viewport-bounded `Query::View` windows and SHALL render image format, dimensions, file size, and bounded-preview availability from the image payload. It MUST NOT read a whole file, own an authoritative viewer session, or require a terminal image protocol.

#### Scenario: F3 opens the cursor file through core
- **WHEN** F3 resolves to `view.open` for a readable cursor file and dispatch succeeds
- **THEN** the TUI opens the full-screen viewer and renders a bounded fresh `Query::View` result for that file

#### Scenario: Text and hex reads match the viewport
- **WHEN** a text or hex file is larger than the visible viewer area
- **THEN** the TUI requests only the current non-zero viewport window and renders no unbounded frontend copy

#### Scenario: Image mode remains terminal-portable
- **WHEN** the viewer query returns an image payload
- **THEN** the TUI shows format, dimensions, file size, and preview availability without requiring Kitty, Sixel, iTerm, or another image protocol

#### Scenario: Failed open leaves browse intact
- **WHEN** `view.open` refuses the cursor target
- **THEN** the TUI remains in browse mode with pane state unchanged and shows the typed reason

### Requirement: Full-view controls use the shared viewer command path
While the full-screen viewer owns input, the TUI SHALL provide row and viewport scrolling, horizontal clipping, reset-to-start, mode switching, numeric goto, and close. Mode, goto, and close actions MUST dispatch the existing `view.set_mode`, `view.goto`, and `view.close` commands. F3 and Esc SHALL close only after `view.close` succeeds; unrelated browse commands MUST NOT run while viewer input is active.

#### Scenario: Viewer navigation requests a fresh bounded window
- **WHEN** the user presses Up, Down, PgUp, PgDn, or Home in full view
- **THEN** the TUI updates the saturating viewer offset and requests a fresh viewport-bounded window without moving a pane cursor

#### Scenario: Horizontal movement is presentation-only
- **WHEN** the user presses Left or Right in full view
- **THEN** visible text or hex content is clipped at the new horizontal offset and no workspace navigation command is dispatched

#### Scenario: Mode keys dispatch shared commands
- **WHEN** the user presses `t`, `h`, `i`, or `a` in full view
- **THEN** the TUI dispatches `view.set_mode` for text, hex, image, or auto, resets presentation offsets after success, and renders a fresh result

#### Scenario: Goto accepts only an unsigned offset
- **WHEN** the user submits a valid unsigned value from the `g` prompt
- **THEN** the TUI dispatches `view.goto`, renders that fresh offset after success, and refuses empty, malformed, or overflowing input without changing the current view

#### Scenario: Close clears the core session before restoring browse
- **WHEN** the user presses Esc or F3 and `view.close` succeeds
- **THEN** the full-screen viewer closes, the core viewer query reports no session, and the prior pane state is rendered

#### Scenario: Viewer mode owns unrelated input
- **WHEN** a browse, file-operation, quick-filter, job-panel, or quick-view chord is entered while full view is active
- **THEN** it does not mutate pane or queue state unless it is one of the viewer controls defined by this requirement

### Requirement: Viewer failures preserve an honest last-good window
The TUI SHALL retain at most the last successful bounded viewer result when a later query, mode change, goto, or close fails. It SHALL show the fresh typed error, mark retained content as stale, and MUST NOT claim that a failed path, mode, or offset became current.

#### Scenario: Failed refresh does not blank useful content
- **WHEN** a fresh viewer query fails after a bounded result was rendered
- **THEN** the prior bounded result remains visible with a stale/error marker and the failed transition is not presented as current

#### Scenario: Failed close keeps viewer ownership
- **WHEN** `view.close` fails
- **THEN** the TUI keeps full-view input ownership and reports the error because the core session may still be active

### Requirement: Quick view follows the active cursor in wide and narrow layouts
The TUI SHALL present quick view only after the composed keymap resolves Ctrl+Q to `view.quick_toggle` and the command succeeds. At widths of 80 columns or greater, the preview SHALL replace the inactive pane. Below 80 columns, it SHALL replace the complete visible list with a full-width preview until toggled off. Ordinary cursor navigation SHALL continue through core and SHALL refresh a bounded `Query::QuickView` for the selected file.

#### Scenario: Wide quick view replaces only the inactive pane
- **WHEN** quick view is enabled at 80 columns or wider
- **THEN** the active pane remains a navigable file list and the inactive pane renders the bounded preview

#### Scenario: Narrow quick view replaces the visible list
- **WHEN** quick view is enabled below 80 columns
- **THEN** the full content region renders the bounded preview until Ctrl+Q toggles it off

#### Scenario: Up and Down select files while preview follows
- **WHEN** the user moves the active cursor while quick view is enabled
- **THEN** the cursor changes through the ordinary core command and the preview refreshes to the new readable file

#### Scenario: Directory selection clears stale preview
- **WHEN** the active cursor moves from a file to a directory or unreadable item
- **THEN** quick view remains enabled and shows an honest no-preview or typed-error state rather than the prior file

### Requirement: Quick-view paging does not move the active cursor
While quick view is enabled, PgUp/PgDn SHALL move the preview by one preview viewport, Left/Right SHALL change the preview's horizontal presentation offset, and Home SHALL reset preview offsets. These controls MUST NOT move the active file cursor. Other ordinary browse/navigation commands SHALL retain their core-resolved meaning.

#### Scenario: Page keys scroll only preview content
- **WHEN** the user presses PgUp or PgDn while quick view is enabled
- **THEN** the requested quick-view offset changes by one non-zero preview viewport and the active cursor id remains unchanged

#### Scenario: Horizontal keys clip preview only
- **WHEN** the user presses Left or Right while quick view is enabled
- **THEN** preview text or hex is clipped at the new horizontal offset and neither pane path nor cursor changes

### Requirement: Quick view restores pane state and remains independent from F3
Disabling quick view SHALL restore both pane listings with their core-owned paths, tabs, cursors, selections, filters, and listing sessions unchanged. Resize between wide and narrow layouts SHALL change presentation only. The F3 viewer session and quick-view session SHALL remain independent, and closing F3 SHALL reveal the still-correct quick-view presentation when quick view remains enabled.

#### Scenario: Toggle off restores exact panes
- **WHEN** Ctrl+Q disables quick view after navigation, paging, and resize
- **THEN** both pane listings reappear with the same current core state they held underneath the preview

#### Scenario: Resize changes only presentation
- **WHEN** an enabled quick view crosses the 80-column boundary in either direction
- **THEN** it moves between inactive-pane and full-width presentation without replacing either pane's core state

#### Scenario: F3 lifecycle does not disable quick view
- **WHEN** F3 opens and closes a full viewer while quick view is enabled
- **THEN** the independent quick-view session remains enabled and resumes against the current active cursor

#### Scenario: Minimum geometry issues no zero-length query
- **WHEN** the terminal cannot form a useful viewer or preview viewport
- **THEN** the TUI shows the minimum-size message and sends neither a zero-length view query nor a zero-length listing query

### Requirement: The real TUI binary proves viewer and quick-view workflows
The change SHALL include an executable pseudo-terminal product loop through the release-shaped `helm-tui` binary. The loop SHALL drive F3 open, bounded scroll, mode change, close, Ctrl+Q enable, cursor-follow, narrow replacement, resize restoration, toggle off, and clean exit through production input and dispatch paths. It SHALL assert fixture-specific rendered content and session cleanup so static labels and no-op handlers cannot pass.

#### Scenario: Product loop proves full-view domain effects
- **WHEN** the viewer acceptance loop opens a distinct text fixture, scrolls, changes to hex, and closes
- **THEN** rendered payloads change through fresh bounded queries and the core viewer session is absent after close

#### Scenario: Product loop proves responsive quick view
- **WHEN** the acceptance loop enables quick view, moves between distinct fixtures, narrows and widens the terminal, and disables quick view
- **THEN** the rendered preview follows the core cursor, occupies the required region at each width, restores the pane listings, and the process exits successfully

### Requirement: The TUI opens a complete search workspace through the shared find path
The TUI SHALL enter a full-screen search workspace only after the composed keymap resolves Alt+F7 to `find.start` and the required core command or live-session resume succeeds. It SHALL provide editable Name, Content, and Root fields, prefill Root from the active pane, and keep all drafts presentational until an explicit start. A rejected start MUST leave the search form and pane state intact with the typed reason.

#### Scenario: Alt+F7 opens search from the active pane
- **WHEN** Alt+F7 resolves to `find.start` in browse mode and dispatch succeeds
- **THEN** the TUI opens the search workspace with Name, Content, and the active-pane Root available for editing

#### Scenario: Enter starts the exact drafted search
- **WHEN** the user submits the search form
- **THEN** the TUI dispatches `find.start` with the drafted Name and any non-empty Content and Root, then requests the first bounded result window after success

#### Scenario: Failed start keeps the form usable
- **WHEN** core rejects `find.start`
- **THEN** the TUI keeps search input ownership, preserves the drafts and panes, and shows the typed reason

### Requirement: Search results remain bounded and core authoritative
The TUI SHALL render find hits only from non-zero viewport-bounded `Query::Find` windows. It MUST NOT keep an authoritative complete hit list or derive completion from local rows. While visible and incomplete it SHALL refresh the current window without applying stale generations; while hidden it SHALL stop frontend polling without cancelling the core worker.

#### Scenario: Visible search reads one viewport
- **WHEN** search results can form a non-zero viewport
- **THEN** every `Query::Find` length matches the bounded result viewport and the rendered rows do not exceed it

#### Scenario: Incomplete search refreshes current core state
- **WHEN** the visible core find session is still streaming or slow
- **THEN** the TUI refreshes the current bounded window and only the newest query generation updates the display

#### Scenario: Minimum geometry issues no query
- **WHEN** the terminal cannot form a useful search result viewport
- **THEN** the TUI shows an actionable size message and issues neither a zero-length find query nor a zero-length pane-listing query

### Requirement: Search progress and failures are honest
The search workspace SHALL distinguish Starting, Searching, Slow, Complete, Failed, empty, typed-query-error, and stale-last-good states. A failed enumeration MUST NOT be presented as a successful zero-hit result. After a fresh query failure, the TUI MAY retain only the last successful bounded window and MUST label it stale with the fresh error.

#### Scenario: Streaming and completion show hit counts
- **WHEN** a bounded find result reports an incomplete or complete phase
- **THEN** the TUI shows the matching progress label and the core-reported hit total

#### Scenario: Failed walk is not empty success
- **WHEN** the core window reports `Failed` with a listing error
- **THEN** the TUI renders Failed and the actionable error rather than Complete or zero-hit success

#### Scenario: Failed refresh preserves labeled useful results
- **WHEN** a query fails after a bounded result window was shown
- **THEN** that last-good window remains visible with stale/error labeling and is not claimed as fresh

### Requirement: Search result navigation and actions preserve ownership
While results own focus, Up/Down, PgUp/PgDn, Home, and End SHALL move the highlighted absolute hit with saturating bounds and bounded paging without moving a pane cursor. Enter SHALL dispatch `find.jump` for the highlighted absolute index, and `f` SHALL dispatch `find.feed_to_listbox`. The TUI SHALL return to browse only after the chosen action succeeds.

#### Scenario: Page navigation moves only the result highlight
- **WHEN** the user pages through a result set larger than the visible viewport
- **THEN** the highlighted absolute hit and bounded result window change while both pane cursors and paths remain unchanged

#### Scenario: Enter jumps through core
- **WHEN** the user presses Enter on a valid highlighted result
- **THEN** the TUI dispatches `find.jump` with its absolute index and returns to panes showing the core-landed parent and cursor only after success

#### Scenario: Feed shows hits in the pane through core
- **WHEN** the user presses `f` with an active find session
- **THEN** the TUI dispatches `find.feed_to_listbox` and returns to panes where the fed pane lists the find hits (core find-results mode) only after success

#### Scenario: Failed result action retains search
- **WHEN** jump or feed is rejected
- **THEN** the search workspace, highlighted hit, and last-good result remain visible with the typed error

### Requirement: Alt+F7 hides and resumes while Escape cancels
While search is visible, Alt+F7 SHALL hide its presentation without dispatching `find.cancel`, allowing the core worker to continue. A later Alt+F7 SHALL resolve through the composed keymap and resume a live session by bounded query without restarting it. Escape SHALL dispatch `find.cancel`; the TUI SHALL close and clear hidden state only after success.

#### Scenario: Repeated Alt+F7 hides live search
- **WHEN** the user presses Alt+F7 while search is visible
- **THEN** the pane workspace reappears, frontend find polling stops, and the core find session remains queryable

#### Scenario: Alt+F7 resumes without restart
- **WHEN** a hidden live find session exists and Alt+F7 resolves to `find.start`
- **THEN** the TUI reopens from a bounded `Query::Find` result without redispatching `find.start` or losing accumulated hits

#### Scenario: Escape destroys the session after success
- **WHEN** the user presses Escape and `find.cancel` succeeds
- **THEN** the TUI returns to browse, clears search presentation state, and a fresh `Query::Find` reports `NoFindSession`

#### Scenario: Failed cancel keeps search ownership
- **WHEN** `find.cancel` fails
- **THEN** the TUI keeps the search workspace active and shows the typed reason because the core session may still exist

### Requirement: Search presentation adapts without losing state
The TUI SHALL render the same search form, actions, result meaning, and lifecycle at wide and narrow terminal widths using all four semantic terminal themes. Resize SHALL change presentation only. Focus, highlight, selection, progress, warning, failure, stale, and completion states MUST remain distinguishable without color alone.

#### Scenario: Narrow search keeps all controls
- **WHEN** the terminal width falls below 80 columns while search is visible
- **THEN** Name, Content, Root, results, actions, progress, and errors remain available with clipped paths and compact labels

#### Scenario: Resize preserves drafts and result position
- **WHEN** a visible search crosses the 80-column boundary in either direction
- **THEN** form drafts, focus, absolute highlighted hit, bounded result offset, and both panes' core state remain unchanged

#### Scenario: Every theme preserves semantic meaning
- **WHEN** System, Dark, Light, or Night Helm is active
- **THEN** the search workspace uses existing semantic roles plus text or markers for every focus, progress, completion, stale, and failure state

### Requirement: The real TUI binary proves the search workflow
The change SHALL include an executable pseudo-terminal product loop through the release-shaped `helm-tui` binary. The loop SHALL drive form entry, start, bounded results, paging, Alt+F7 hide/resume, jump, feed-to-listbox, Escape cancellation, responsive resize, and clean exit through production input and dispatch paths. It SHALL assert fixture-specific hits, pane cursor/selection effects, session cleanup, and changed render states so static labels and no-op handlers cannot pass.

#### Scenario: Product loop proves search and resume
- **WHEN** the acceptance loop searches a distinct nested fixture corpus, pages results, hides, and resumes
- **THEN** fixture-specific bounded hits and accumulated session state remain visible without restarting the search

#### Scenario: Product loop proves jump feed and cleanup
- **WHEN** the acceptance loop jumps to one hit, reruns search, feeds compatible hits, and cancels
- **THEN** the pane path/cursor and selection change as required, a fresh find query reports no session, and the process exits successfully

### Requirement: The TUI presents the shared command catalog through Ctrl+P
The TUI SHALL open a full-screen command palette only after the composed keymap
resolves input to `palette.open` and that UI-entry command succeeds. It SHALL
read commands through the bounded frontend command query, filter and page the
queried catalog, show current bindings, and dispatch the selected command
through the ordinary command path. Commands whose required arguments have no
TUI prompt MUST fail visibly rather than receive invented values or report
success.

#### Scenario: Palette opens the connection manager
- **WHEN** the user presses Ctrl+P, filters to Open Connection Manager, and confirms it
- **THEN** `palette.open` and `connections.manager_open` run through the shared command path and the full-screen connection manager opens

#### Scenario: Unsupported arguments fail honestly
- **WHEN** a palette selection requires arguments for which the TUI has no interaction
- **THEN** the command is rejected with its typed reason and no domain state is reported changed

#### Scenario: Palette remains bounded across resize
- **WHEN** the palette contains more commands than the visible terminal rows or the terminal is resized
- **THEN** it queries and renders a non-zero bounded window, or shows an actionable minimum-size message without issuing a zero-length query

### Requirement: The TUI attaches and diagnoses the saved-connections store
`helm-tui` SHALL resolve and attach the same default or injected
`ConnectionStore` policy used by the other frontends when opening its workspace.
A store-resolution or load failure MUST NOT prevent browsing and MUST remain
visible to the connection manager instead of becoming a silent empty list.

#### Scenario: Missing store starts empty
- **WHEN** the TUI opens with a valid connections path whose file does not exist
- **THEN** browsing remains available and the manager shows an empty fresh connection list

#### Scenario: Malformed store does not masquerade as empty
- **WHEN** the configured connections file contains malformed TOML
- **THEN** browsing remains available and the manager reports the typed load failure rather than a fresh empty list

### Requirement: The TUI manages saved connections through core commands
The full-screen connection manager SHALL show nickname, kind, endpoint, remote
root, auto-reconnect, connected state, and credential-on-file state from a fresh
`Query::Connections`. It SHALL support create, edit, save, refresh, confirmed
delete, disconnect, and open through the existing connection and location
commands. Every successful mutation MUST be followed by a fresh query, and row
selection SHALL reconcile by nickname when possible.

#### Scenario: Save and edit refresh the queried row
- **WHEN** the user creates or edits a valid SFTP form and saves it
- **THEN** `connections.save` is dispatched and a fresh connection query shows the persisted non-secret fields

#### Scenario: Delete requires confirmation
- **WHEN** the user requests deletion of a saved connection
- **THEN** no deletion occurs until the user confirms, after which `connections.delete` runs and a fresh query no longer contains the nickname

#### Scenario: Connected entry disconnects through its location id
- **WHEN** the user disconnects a connected saved entry
- **THEN** `locations.disconnect` runs with the queried location id and a fresh query shows the entry disconnected

### Requirement: Connect uses the keychain and opens the remote pane
For an entry with a credential on file, Connect SHALL dispatch
`connections.connect` without a password. For an entry without one, Connect
SHALL collect a transient password and dispatch `locations.connect` with
`store_password: true`. After connect succeeds, the TUI SHALL refresh the
connection record and dispatch `locations.open` for its location id and the
active pane. A failed Open MUST leave the manager visible with the connected
state and error.

#### Scenario: Stored credential connects and opens
- **WHEN** the user connects an entry whose query reports a credential on file
- **THEN** `connections.connect` carries no password, the refreshed entry becomes connected, and its remote location opens in the active pane

#### Scenario: First-time password is stored outside the connections file
- **WHEN** the user connects an entry without a credential and submits a valid password
- **THEN** `locations.connect` stores the password through the credential store, the refreshed entry reports the credential, the remote opens, and the connections TOML contains no secret

#### Scenario: Open failure preserves connected truth
- **WHEN** connect succeeds but opening the resulting location fails
- **THEN** the manager remains open showing the refreshed connected entry and the typed open error

### Requirement: Host-key prompts preserve the trust boundary
The TUI SHALL derive first-seen and mismatch behavior only from structured
host-key error kinds. A first-seen key SHALL show host and port and allow
accept-and-retry with the exact pending connection and
`accept_new_host_key: true`. A mismatch SHALL show a refusal with no accept
action. The visible password draft SHALL clear after submit, and all pending
secret state MUST clear after success, mismatch, failure, abort, or manager
close.

#### Scenario: First-seen key accepts and retries
- **WHEN** a connect attempt returns `HostKeyUntrusted` and the user accepts
- **THEN** the TUI retries the same connection with accept-new enabled and clears the pending secret after the attempt completes

#### Scenario: Changed key cannot be accepted
- **WHEN** a connect attempt returns `HostKeyMismatch`
- **THEN** the TUI explains the refusal, offers no accept action, and clears pending secret state

#### Scenario: Abort clears a first-time secret
- **WHEN** the user aborts a password or first-seen host-key prompt
- **THEN** the manager returns to its list without dispatching a trusted retry and retains no pending password

### Requirement: Connection failures preserve an honest last-good result
The TUI SHALL retain at most the last successful bounded connection result when
a later query or action fails, mark retained data stale, and show the new typed
error. Nested password, host-key, and delete prompts SHALL own input until they
are resolved or cancelled.

#### Scenario: Refresh failure keeps marked context
- **WHEN** the manager has rendered a successful query and a later refresh fails
- **THEN** the prior bounded rows remain visible as stale beside the current error and are not presented as fresh state

#### Scenario: Nested prompt blocks manager shortcuts
- **WHEN** a password, host-key, or delete prompt is active
- **THEN** unrelated manager and pane commands do not execute until that prompt is resolved or cancelled

### Requirement: The real TUI binary proves the connection workflow
The change SHALL include an executable pseudo-terminal product loop through the
release-shaped `helm-tui` binary and an isolated SFTP fixture. The loop SHALL
drive Ctrl+P, manager open, save, first-time password, TOFU accept, connect and
remote open, disconnect, delete, and mismatch refusal through production input
and dispatch paths. It MUST assert remote listing content, queried connection
transitions, secret-free persisted TOML, and the absence of an accept route for
the mismatch so a no-op UI or handler cannot pass.

#### Scenario: PTY loop proves domain effects and trust refusal
- **WHEN** the connection-manager product loop runs with isolated stores, known-hosts, credentials, queue, settings, and SFTP data
- **THEN** the real binary opens the remote fixture, observes the required lifecycle states, leaves only non-secret connection data, refuses the changed key, and exits successfully

### Requirement: The TUI exposes the shared locations picker

The TUI SHALL open a bounded locations picker after the layered keymap resolves `panel.drive_menu`, using the command's pane argument as the target. Rows MUST come from `Query::Locations`, show location kind, root, and honest capacity text, and support arrow-key selection, Enter to dispatch `locations.open`, and Escape to return without navigation. Known capacity SHALL state available and total space; absent capacity SHALL be shown as unknown. The TUI MUST NOT enumerate drives or calculate capacity itself.

#### Scenario: Alt+F1 opens queried left-pane locations
- **WHEN** Alt+F1 resolves to `panel.drive_menu` with `pane=left`
- **THEN** the TUI shows bounded `Query::Locations` rows targeted at the left pane

#### Scenario: Capacity text comes from wire bytes
- **WHEN** a queried location has known total and available bytes
- **THEN** the row shows both values in human-readable capacity text

#### Scenario: Enter opens selected location
- **WHEN** the user selects a location and presses Enter
- **THEN** `locations.open` runs with that location id and the stored target pane, then normal browse resumes

#### Scenario: Escape cancels picker
- **WHEN** the locations picker owns input and the user presses Escape
- **THEN** normal browse resumes without a location-open command

### Requirement: The TUI attaches and diagnoses the hotlist store
`helm-tui` SHALL resolve `HELM_HOTLIST_FILE` or the core default hotlist path and attach the loaded store to its in-process workspace. A missing file SHALL attach as an empty store. A resolution or load failure MUST NOT prevent browsing and MUST remain available as a typed startup diagnostic. A TUI hotlist picker is outside this requirement.

#### Scenario: Seeded store reaches the in-process workspace
- **WHEN** the TUI opens with an isolated hotlist file containing a valid entry
- **THEN** a normal in-process `Query::Hotlist` returns that entry

#### Scenario: Malformed store preserves browse
- **WHEN** the TUI opens with malformed hotlist TOML
- **THEN** panes remain usable, no broken store is attached, and the startup diagnostic names the hotlist failure

### Requirement: Night Helm identity colors on truecolor terminals

The TUI theme layer SHALL render the identity's RGB values derived from the
Mk II dark tokens (navy surfaces, brass accent, sky-blue directories) when the
persisted theme resolves to `night-helm` and the terminal advertises truecolor
support (`COLORTERM` of `truecolor` or `24bit`). On terminals without the
advertisement it SHALL keep the existing named-terminal-color mapping, so the
TUI never emits RGB sequences a terminal did not claim to support. The theme
SHALL continue to resolve per frame from the same settings store as the
desktop.

#### Scenario: Truecolor terminal shows the identity

- **WHEN** `COLORTERM=truecolor` and the theme is `night-helm`
- **THEN** the TUI styles resolve to the Mk II RGB palette

#### Scenario: Named-color fallback preserved

- **WHEN** `COLORTERM` is unset and the theme is `night-helm`
- **THEN** the TUI styles resolve to the existing named terminal colors,
  byte-identical to today's mapping

### Requirement: Single static Linux binary packaging

The project SHALL provide a repeatable packaging script that builds `helm-tui`
as a statically linked `x86_64-unknown-linux-musl` release binary and writes
it, with a SHA-256 checksum, to a `dist/` output directory. The script SHALL
verify static linkage (dynamic-executable probes such as `ldd` report no
dynamic interpreter) and SHALL fail when the artifact is dynamically linked.
The build SHALL run inside a container so a host with only Docker can produce
the artifact without installing a musl toolchain.

#### Scenario: Packaging produces a verified static artifact

- **WHEN** the packaging script runs on a host with Docker and no musl
  toolchain
- **THEN** it emits `dist/helm-tui-<version>-x86_64-linux-musl` plus a
  `.sha256` file, and its static-linkage check passes

#### Scenario: Dynamic output fails the gate

- **WHEN** the produced binary requires a dynamic interpreter
- **THEN** the script exits non-zero and names the failed static check

### Requirement: Plain-SSH acceptance loop for the packaged binary

The change SHALL include an executable acceptance loop that runs the packaged
static `helm-tui` binary on a glibc-free sshd host (containerized, ephemeral
keys, key-only auth) and drives it from the local machine through a genuine
`ssh` PTY session. The loop SHALL cover the daily workflow — startup render,
pane navigation, Ctrl+F quick filter, selection, F5 copy, F3 view, Alt+F7
search, and clean exit — through production input and dispatch paths, and
SHALL assert fixture-specific rendered content and exact copied destination
bytes so static labels and no-op handlers cannot pass.

#### Scenario: Daily workflow passes over real ssh

- **WHEN** the acceptance loop runs against the packaged binary on the
  glibc-free ssh host
- **THEN** every workflow step asserts fixture-specific evidence (rendered
  hits, viewer content, copied bytes read back over ssh) and the session
  exits cleanly

#### Scenario: Packaging reality is enforced by the runtime

- **WHEN** the binary under test is dynamically linked against glibc
- **THEN** it cannot start on the glibc-free ssh host and the loop fails

### Requirement: Trash asks for confirmation in-app

An unconfirmed `file.trash` refused by core with `ConfirmationRequired` SHALL
park behind the same y/n prompt shape as permanent delete, naming the target
and showing the refusal's core-produced reason (which distinguishes trash
from the permanent fallback). `y` SHALL re-issue `file.trash` with
`{"confirmed": true}`; `n`/`Esc` SHALL cancel with nothing trashed. No chord
SHALL ever carry `{"confirmed": true}` for `file.trash` either.

#### Scenario: F8 prompts, y trashes

- **WHEN** F8 is pressed at the shipped default (`confirm_trash = true`) and
  the user answers `y`
- **THEN** the cursor target leaves its location via a confirmed re-dispatch
  of `file.trash`

#### Scenario: F8 prompts, n cancels

- **WHEN** F8 is pressed and the user answers `n` or `Esc`
- **THEN** the prompt closes and the target file still exists

