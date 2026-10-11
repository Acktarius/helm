## MODIFIED Requirements

### Requirement: Name prompt and conflict banner
Commands that require a name SHALL open a bounded input dialog before dispatch. Jobs awaiting conflict decisions SHALL surface a banner and an inspectable decision dialog that dispatch ordinary resolve commands without leaving the TUI. Dialogs SHALL show the addressed target, keep input/errors separate from actions, preserve drafts across resize and return focus on dismissal. Small terminals SHALL use a scrollable body with visible actions or an actionable minimum-size state; safety text MUST NOT be silently truncated.

#### Scenario: F7 prompts then mkdir
- **WHEN** F7 is pressed and the user enters a non-empty name
- **THEN** `file.mkdir` is dispatched with that name

#### Scenario: Parked conflict can be resolved from the banner
- **WHEN** a job is `AwaitingDecision`
- **THEN** the TUI offers resolve actions that call the ordinary conflict-resolution command path

#### Scenario: Resize preserves prompt ownership
- **WHEN** a user resizes while editing a name or inspecting a conflict
- **THEN** the draft and addressed target remain unchanged, background keys do not execute, and Escape dismisses without resolving the job

#### Scenario: Conflict facts and choices retain one addressed observation
- **WHEN** a conflict dialog opens and another job arrives, queue order changes or the captured job advances or terminates
- **THEN** source/target/existing-kind/size and job ID stay captured, missing facts are labelled unavailable, the old decision cannot resolve a different conflict, and refusal retains local inspection/apply-to-all state until explicit dismissal and review

#### Scenario: Explicit review refreshes only the captured job
- **WHEN** v Review is used after the captured job advances to a new parked conflict
- **THEN** a bounded query for that same ID refreshes facts/generation and resets action/apply-to-all focus; terminal or missing jobs refuse without reopening work or retargeting another job

#### Scenario: Conflict controls remain reachable in a short terminal
- **WHEN** the dialog resizes through wide, narrow and 24x6 geometry
- **THEN** its full escaped body remains scrollable, fixed overwrite/skip/rename/fail actions and apply-to-all stay reachable, Tab/Shift+Tab changes action focus, and initial Enter leaves the job parked

#### Scenario: Destructive decision remains readable
- **WHEN** a confirmation includes long targets or a permanent-delete subset
- **THEN** its full reason is inspectable, actions remain reachable, the existing y/n behavior is retained, and Enter on initial focus cannot authorize destruction

#### Scenario: Confirmation retains its captured action after refusal
- **WHEN** cursor, marks, tab, listing source or a watch replacement changes after a destructive confirmation opens
- **THEN** y/Y resubmits the original command and bounded capture, typed refusal retains its exact core target/reason and local error, no destructive job is queued, and n/N/Escape dismisses without restoring old marks or dispatching background actions

#### Scenario: Cancel confirmation pins the original job
- **WHEN** queue reorder, completion, selection change or resize occurs while cancel confirmation is open
- **THEN** y/Y addresses the job ID captured on opening, current/terminal outcome remains authoritative, Enter cannot cancel and n/N/Escape leaves the job unchanged

#### Scenario: Name dialog captures the displayed Find source
- **WHEN** rename opens over fed Find results with unrelated underlying directory marks
- **THEN** its target and capture identify the visible full-path hit; later cursor movement retains that original addressed hit, submission renames within its parent and underlying marks/bytes survive

#### Scenario: Find rename refusal preserves the edit
- **WHEN** the search session is cancelled/replaced, results close or the captured route changes while a name dialog is open
- **THEN** Enter queues no job and retains the exact original arguments, target, draft and typed local error through resize; Escape dismisses to current browse focus

### Requirement: The TUI exposes aggregate queue progress
The TUI SHALL render an always-visible activity strip derived from authoritative bounded queue queries, not event payload detail. One unfinished job SHALL have its own label, state and progress. Two SHALL have separate rows when terminal height permits; otherwise the priority job and remaining count SHALL be shown. Many SHALL show the priority job and an authoritative unfinished count with access to the full Jobs panel. Awaiting-decision and failed outcomes SHALL remain visible ahead of ordinary progress. Any aggregate progress SHALL include active jobs only, never terminal jobs. Unknown totals SHALL render as indeterminate, and a missing engine SHALL render writes-unavailable with its reason. Global Undo SHALL retain its authoritative availability and refusal behavior.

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

#### Scenario: Two operations fit available height
- **WHEN** two unfinished jobs exist at 120×36
- **THEN** each has a labelled activity row, while at 80×24 a compact priority row and remaining count preserve the file viewport

### Requirement: Job events invalidate TUI job queries
The TUI SHALL treat `JobUpdated` as invalidation of authoritative `Query::QueueSummary`, the visible bounded `Query::QueueWindow` and affected displayed or independently captured `Query::Job` observations. It SHALL refresh `Query::JobErrors` only while those errors are visible. It MUST NOT derive progress, conflict content, errors, or terminal state solely from an event, and MUST NOT refresh file listings solely because a job event arrived. Hidden and minimum-size surfaces SHALL issue no queue content queries, and frontend job caches SHALL retain only bounded visible/featured/captured identities.

#### Scenario: Job update refreshes queried state
- **WHEN** `JobUpdated` identifies a job whose progress or state changed
- **THEN** the TUI re-queries queue/job state and renders the query result

#### Scenario: Missed event is recoverable
- **WHEN** one or more job events are missed and the TUI later queries jobs
- **THEN** the current strip and panel state are reconstructed without lost required state

#### Scenario: Job event does not invalidate listings
- **WHEN** `JobUpdated` arrives without a listing event
- **THEN** job queries refresh and no list-window query is triggered solely by that event

#### Scenario: Offscreen events do not build a full queue cache
- **WHEN** a batch identifies many jobs outside the current bounded page, featured rows and captured controls
- **THEN** the visible summary is invalidated without fetching each offscreen job, scanning all pages or retaining an ever-growing per-job generation map

### Requirement: Night Helm identity colors on truecolor terminals
The TUI theme layer SHALL render identity RGB values derived from the finalized workspace-refresh night-helm desktop roles when the persisted theme is night-helm and COLORTERM advertises truecolor or 24bit. Otherwise it SHALL use a portable semantic named-terminal-color mapping and MUST NOT emit unsupported RGB sequences. The named fallback SHALL preserve independent cursor/selection meaning with a distinct selection fill and readable essential metadata without redundant DIM; it is not required to remain byte-identical to the pre-redesign styles. Theme resolution SHALL continue per frame from the shared settings store. Desktop layout, icon bitmaps and density geometry MUST NOT migrate into terminal rendering.

#### Scenario: Truecolor terminal shows the identity
- **WHEN** COLORTERM=truecolor and theme is night-helm
- **THEN** TUI semantic colors match the finalized refreshed Night RGB roles through a checked mapping

#### Scenario: Named-color fallback preserved
- **WHEN** COLORTERM is unset and theme is night-helm
- **THEN** TUI styles use named terminal colors without RGB sequences, retain distinct cursor and selection meaning, and keep essential metadata readable without redundant DIM

### Requirement: Search results remain bounded and core authoritative
The TUI SHALL obtain lifecycle, submitted criteria, outcome and coverage from `Query::FindStatus` and render hits only from non-zero viewport-bounded `Query::FindResults` windows for the addressed session and view. It MUST NOT keep an authoritative complete hit list or derive completion from local rows. While visible and incomplete it SHALL refresh the current window without applying stale session/view generations; while hidden it SHALL stop frontend polling without cancelling the core worker.

#### Scenario: Visible search reads one viewport
- **WHEN** search results can form a non-zero viewport
- **THEN** every `Query::FindResults` length matches the bounded result viewport and the rendered rows do not exceed it

#### Scenario: Incomplete search refreshes current core state
- **WHEN** the visible core find session is still streaming or slow
- **THEN** the TUI refreshes its addressed status and current bounded window and only the newest matching session/view generation updates the display

#### Scenario: Minimum geometry issues no query
- **WHEN** the terminal cannot form a useful search result viewport
- **THEN** the TUI shows an actionable size message and issues neither a zero-length find-results query nor a zero-length pane-listing query

### Requirement: Search progress and failures are honest
The search workspace SHALL distinguish Starting, Searching, Slow, Complete, Stopped, partial coverage, Failed, empty, typed-query-error, and stale-last-good states using shared status, outcome and coverage. A failed enumeration MUST NOT be presented as a successful zero-hit result. After a fresh query failure, the TUI MAY retain only the last successful bounded window and MUST label it stale with the fresh error. Skipped/unknown content MUST NOT be presented as a negative content match.

#### Scenario: Streaming and completion show hit counts
- **WHEN** addressed find status and its bounded results report an incomplete or complete phase
- **THEN** the TUI shows the matching progress label and core-reported collected and filtered totals, without inferring completion from visible rows

#### Scenario: Failed walk is not empty success
- **WHEN** core status reports a failed outcome with a listing error
- **THEN** the TUI renders Failed and the actionable error rather than Complete or zero-hit success

#### Scenario: Failed refresh preserves labeled useful results
- **WHEN** a query fails after a bounded result window was shown
- **THEN** that last-good window remains visible with stale/error labeling and is not claimed as fresh

#### Scenario: Stop retains honest partial results
- **WHEN** the user stops an incomplete search
- **THEN** `find.stop` keeps the session and collected hits queryable, and shared stopped/coverage state remains distinct from complete coverage and Escape cancellation

### Requirement: Search result navigation and actions preserve ownership
While results own focus, Up/Down, PgUp/PgDn, Home, and End SHALL move the highlighted hit with saturating bounds and bounded paging without moving a pane cursor. Absolute positions SHALL be presentation only; action identity SHALL be the captured session and stable hit. Enter SHALL dispatch `find.jump` for that identity, and `f` SHALL dispatch `find.feed_to_listbox` for the collected session rather than a local filtered window. The TUI SHALL return to browse only after the chosen action succeeds. Fed results SHALL remain a flat full-path overlay over a living directory; selection, sort and quick-filter actions over that overlay SHALL not contaminate the underlying directory. Close results SHALL address the exact tab and preserve its directory state without cancelling the shared search.

#### Scenario: Page navigation moves only the result highlight
- **WHEN** the user pages through a result set larger than the visible viewport
- **THEN** the highlighted stable hit and bounded result window change while both pane cursors and paths remain unchanged

#### Scenario: Enter jumps through core
- **WHEN** the user presses Enter on a valid highlighted result
- **THEN** the TUI dispatches `find.jump` with its captured session and hit and returns to panes showing the core-landed parent and exact hit cursor only after success

#### Scenario: Feed shows hits in the pane through core
- **WHEN** the user presses `f` with an active find session
- **THEN** the TUI dispatches `find.feed_to_listbox` and returns to panes where the fed pane lists the collected find hits in core find-results mode only after success

#### Scenario: Failed result action retains search
- **WHEN** jump or feed is rejected
- **THEN** the search workspace, highlighted hit, and last-good result remain visible with the typed error

#### Scenario: Closing the addressed overlay restores the directory
- **WHEN** Close results is chosen for a fed tab while another tab remains fed
- **THEN** `find.close_results` restores only that exact tab's living directory path, surviving cursor/selection, sort, filter and history, leaves the other overlay and shared search intact, and never substitutes a replacement tab for a missing ID

### Requirement: Alt+F7 hides and resumes while Escape cancels
While search is visible, Alt+F7 SHALL hide its presentation without dispatching `find.cancel`, allowing the core worker to continue. A later Alt+F7 SHALL resolve through the composed keymap and resume a live session through addressed status and bounded results without restarting it. Escape SHALL dispatch `find.cancel`; the TUI SHALL close and clear hidden state only after success.

#### Scenario: Repeated Alt+F7 hides live search
- **WHEN** the user presses Alt+F7 while search is visible
- **THEN** the pane workspace reappears, frontend find polling stops, and the core find session remains queryable

#### Scenario: Alt+F7 resumes without restart
- **WHEN** a hidden live find session exists and Alt+F7 resolves to `find.start`
- **THEN** the TUI reopens from its `Query::FindStatus` and bounded `Query::FindResults` without redispatching `find.start` or losing accumulated hits

#### Scenario: Escape destroys the session after success
- **WHEN** the user presses Escape and `find.cancel` succeeds
- **THEN** the TUI returns to browse, clears search presentation state, and a fresh `Query::FindStatus` reports `NoFindSession`

#### Scenario: Failed cancel keeps search ownership
- **WHEN** `find.cancel` fails
- **THEN** the TUI keeps the search workspace active and shows the typed reason because the core session may still exist

### Requirement: Search presentation adapts without losing state
The TUI SHALL render the same search form, actions, result meaning, and lifecycle at wide and narrow terminal widths using all four semantic terminal themes. Resize SHALL change presentation only. Focus, stable highlighted hit, selection, progress, warning, failure, stale, stopped, partial and completion states MUST remain distinguishable without color alone.

#### Scenario: Narrow search keeps all controls
- **WHEN** the terminal width falls below 80 columns while search is visible
- **THEN** Name, Content, Root, criteria, results, actions, progress, and errors remain reachable with clipped paths and compact labels

#### Scenario: Resize preserves drafts and result position
- **WHEN** a visible search crosses the 80-column boundary in either direction
- **THEN** form drafts, focus, selected stable session/hit, bounded result offset, and both panes' core state remain unchanged

#### Scenario: Every theme preserves semantic meaning
- **WHEN** System, Dark, Light, or Night Helm is active
- **THEN** the search workspace uses semantic roles plus text or markers for every focus, progress, completion, stopped, partial, stale, and failure state

### Requirement: The real TUI binary proves the search workflow
The change SHALL include an executable pseudo-terminal product loop through the release-shaped `helm-tui` binary. The loop SHALL drive form entry, start, bounded results, paging, Alt+F7 hide/resume, jump, feed-to-listbox, addressed close-results, Escape cancellation, responsive resize, and clean exit through production input and dispatch paths. It SHALL assert fixture-specific hits, exact hit cursor/path effects, preservation/restoration of the living underlying directory, session cleanup, and changed render states so static labels and no-op handlers cannot pass.

#### Scenario: Product loop proves search and resume
- **WHEN** the acceptance loop searches a distinct nested fixture corpus, pages results, hides, and resumes
- **THEN** fixture-specific bounded hits and accumulated session state remain visible without restarting the search

#### Scenario: Product loop proves jump feed and cleanup
- **WHEN** the acceptance loop jumps to one hit, reruns search, feeds compatible hits, closes the addressed overlay, and cancels
- **THEN** the exact hit parent/cursor lands, overlay selection/sort/filter commands leave underlying directory state intact, close restores that state without a new history entry, a fresh find-status query reports no session after cancellation, and the process exits successfully

### Requirement: The TUI manages saved connections through core commands
The full-screen connection manager SHALL show nickname, kind, endpoint, remote root, auto-reconnect, connected state, and credential-on-file state from fresh shared connection observations. It SHALL support create, edit, save-only, rename, refresh, confirmed forget, disconnect, and open through existing stable-record connection and location commands. Every successful mutation MUST be followed by a fresh query, and row selection SHALL reconcile by `ConnectionInfo.id`, never a duplicate or changed nickname.

#### Scenario: Save and edit refresh the queried row
- **WHEN** the user creates or edits a valid connection form and saves it
- **THEN** `connections.create` or addressed `connections.update` is dispatched and a fresh connection query shows the persisted non-secret fields under the same stable record identity

#### Scenario: Delete requires confirmation
- **WHEN** the user requests forgetting a saved connection
- **THEN** no deletion occurs until the user confirms, after which `connections.forget` addresses its captured record ID and a fresh query no longer contains that record

#### Scenario: Connected entry disconnects through its location id
- **WHEN** the user disconnects a connected saved entry
- **THEN** `locations.disconnect` runs with the queried location ID and a fresh query shows the entry disconnected, while affected panes expose typed unavailable routes rather than actionable stale file rows

### Requirement: Connect uses the keychain and opens the remote pane
Connect SHALL use the shared addressed connection-attempt path with captured pane, tab and route generation. For an entry with a credential on file it SHALL not collect or send a password. For an entry without one, it SHALL collect only a transient SFTP password and request keychain storage only with explicit consent and successful authentication. SMB authentication SHALL remain OS-owned. Connection, folder listing/open, record save and requested keychain write SHALL remain separate truthful outcomes; a failed Open MUST leave the manager visible with the connected state and error. Late completion MUST NOT retarget a changed or closed tab. Trust checks, changed-key refusal and secret-free diagnostics/stores/evidence SHALL be preserved; secret drafts SHALL clear on dismissal.

#### Scenario: Stored credential connects and opens
- **WHEN** the user connects an entry whose query reports a credential on file
- **THEN** its shared attempt carries no password, refreshed connection truth becomes connected, and successful Open addresses the captured pane/tab/route intent without stealing a changed tab

#### Scenario: First-time password is stored outside the connections file
- **WHEN** the user connects an entry without a credential, submits a valid password and explicitly consents to remembering it
- **THEN** successful authentication permits the shared credential-store write, the refreshed record reports the actual keychain outcome, successful Open reaches the captured remote intent, and structured connection files contain no secret

#### Scenario: Open failure preserves connected truth
- **WHEN** connect succeeds but opening the resulting location fails
- **THEN** the manager remains open showing refreshed connected truth and the typed open error, with an addressed retry that does not repeat successful connection or silently store credentials

## ADDED Requirements

### Requirement: Terminal workspace has an adaptive content hierarchy
The TUI SHALL render pane identity/tabs, location/path, adaptive aligned columns, a bounded file viewport and one summary footer. The filename SHALL retain its extension; metadata SHALL align independently of filename length. At 80×24 with a closed filter and one activity row, both panes SHALL expose at least 15 file rows. Width decisions SHALL use each pane's actual rectangle; Modified, Ext and Size SHALL collapse in that order. Below 80 columns only the active pane SHALL render, with the other pane identifiable as the destination. Compact browse SHALL remain usable at 24×6; smaller unusable geometry SHALL issue no content-window queries.

#### Scenario: Long filename does not displace metadata
- **WHEN** a row contains a long, wide-character or combining-character filename
- **THEN** clipping respects terminal cell width, metadata stays in its column, and the full authoritative name remains inspectable without emitting control sequences

#### Scenario: Resize preserves both panes
- **WHEN** the terminal moves between 120×36, 80×24 and 60×20
- **THEN** the correct pane layout renders without overlap and paths, tabs, cursors, selection and filters remain unchanged

#### Scenario: Chrome uses bounded shared state
- **WHEN** tabs overflow or a footer needs selected totals or capacity
- **THEN** the active tab remains reachable, each capacity is shown once or as unavailable, and the TUI does not fetch the entire listing to compute chrome

#### Scenario: Full name and paths remain inspectable
- **WHEN** the named pane-details command opens after a bounded pane window was rendered
- **THEN** full escaped paths and the current cursor name remain inspectable with scrolling, without another listing/content-window read

#### Scenario: Cursor ownership changes before repaint
- **WHEN** the cursor, active tab or source changes, including feeding Find results
- **THEN** details uses core's current CursorPath and does not present the prior cached row as current

### Requirement: Terminal cursor and selection remain independent
Every listing SHALL reserve independent cursor and selection markers. The active cursor SHALL use a brass marker in the explicit refresh palettes, and selected rows SHALL use a distinct selection fill with readable text. An inactive cursor SHALL remain identifiable without appearing active. All combinations SHALL retain meaning in System, named ANSI and colorless rendering. Explicit RGB Daylight and Night roles SHALL derive from finalized desktop semantic colors through tested mappings; existing theme IDs and System terminal-owned colors SHALL be preserved.

#### Scenario: Cursor lands on a selected file
- **WHEN** the core cursor moves onto a selected row and later the other pane becomes active
- **THEN** both markers remain visible, selection remains selected, and only the cursor's active treatment changes

#### Scenario: Plain terminal has no special glyph support
- **WHEN** truecolor or box-drawing support is unavailable
- **THEN** the TUI remains operable with named colors and ASCII markers without requiring a special font, mouse or graphics protocol

### Requirement: Terminal task surfaces share layout and focus rules
Find, viewer/quick view, Locations/network/connections, Jobs, Settings, Help and Commands SHALL use consistent title, content, local status and action regions. Input ownership, drafts and addressed IDs SHALL survive resize and background updates. Hints SHALL come from live terminal bindings for registered commands and the actual mode bindings for local actions. Existing query bounds, find hide/cancel semantics, quick-view restoration, trust refusal and destructive confirmation contracts SHALL remain intact.

#### Scenario: Typing cannot trigger a global action
- **WHEN** a text or secret field owns input
- **THEN** printable characters including q edit that field, pane/file commands do not run, and secrets do not appear in logs or saved design evidence

#### Scenario: Search or viewer restores browse
- **WHEN** the user completes or dismisses find, F3 or quick view through its existing command path
- **THEN** core session effects match that path and the exact underlying pane state and appropriate focus return

#### Scenario: Remote recovery is authoritative
- **WHEN** a network route is unavailable or a connection attempt changes state
- **THEN** the terminal renders the shared route/attempt observation, offers only state-valid addressed controls, retains trust checks, and does not start a separate retry scheduler or use stale rows for file actions

### Requirement: Terminal Jobs separates active work and history with bounded details
Jobs SHALL open to Active, offer separate History, keep selection by stable job ID and expose state-valid controls. The selected job's transfer detail SHALL use the shared bounded observations for overall/current-file progress, paths, measured rate/time and file outcomes. Missing metrics SHALL be labelled unknown. Details SHALL use a split view when wide and a stacked or dedicated view when narrow. Pause, ordinary/recovered resume, cancel, conflict and error paging contracts SHALL remain unchanged.

#### Scenario: Queue reorder cannot retarget a control
- **WHEN** an update reorders or completes the selected job while a confirmation is open
- **THEN** the action remains addressed to that job ID and a stale or invalid action is refused honestly

#### Scenario: Active and History retain independent bounded selection
- **WHEN** Jobs opens, changes between Active and History, reorders or shrinks its current page
- **THEN** it opens to Active, remembers each view's stable selected ID/page, uses the view's authoritative total/order generation and a geometry-bounded window capped at 128, and preserves off-page or newly terminal inspection without an all-page scan

#### Scenario: Background refresh cannot authorize an unseen conflict
- **WHEN** Jobs painted one parked collision and another consumer advances that same job to a distinct collision before the old choice is used
- **THEN** the old displayed/captured generation refuses without changing the second target bytes; v Review queries only that same job and explicitly paints its new facts before a fresh choice is authorized

#### Scenario: Partial job surfaces do not authorize collision decisions
- **WHEN** an ordinary List repaint or navigation displays a fresh collision, or Details or Issues opens from that List
- **THEN** eligible conflict keys refuse without resolving the collision until Enter opens Actions or v Review explicitly presents the same job's captured generation, source, target, existing kind and size; primary Pause/Resume, captured cancellation and ineligible conflict-key no-ops retain their existing behavior

#### Scenario: Actions preserves line breaks as path identity
- **WHEN** a parked conflict's source or target contains LF or CRLF, including text resembling a fact label
- **THEN** Actions escapes each complete path before adding structural lines, and its full escaped source, target, generation, existing kind and size remain inspectable through narrow scrolling, resize and explicit same-job v Review without changing its captured address or fixed valid controls

#### Scenario: Inspection owns an address independently of the list
- **WHEN** the list's selected row or Active/History view changes while Actions or a cancellation confirmation retains a captured job
- **THEN** inspection/control keeps that exact ID, unknown-job and query-refusal outcomes remain distinct, and successful stale Pause/Cancel is followed by an authoritative exact-ID query rather than a fabricated Paused/Cancelled outcome

#### Scenario: Details fetch only visible work
- **WHEN** the user opens one job's details and pages outcomes
- **THEN** only bounded windows for that job are requested, terminal failures stay terminal, and no frontend estimates are substituted for missing measurements

#### Scenario: Details adapt without losing their captured address
- **WHEN** d Details opens, switches Overview/Files/Issues or resizes between split, stacked and dedicated layouts
- **THEN** the captured job remains inspectable with full escaped route/row paths, independently labelled overall/current-file work, explicit unknown measurements and body-derived windows capped at 128; closing or minimum geometry stops detail reads

#### Scenario: Painted issues acknowledge only their displayed version
- **WHEN** the shipping terminal draw succeeds after rendering one job's Issues version and another failure has since arrived
- **THEN** acknowledgement names exactly that rendered job ID/version, an explicit summary refresh retains attention for unseen issues, failures/history remain intact, and hidden/minimum/query-error/failed-output frames acknowledge nothing

#### Scenario: Provider waiting is observation rather than retry authority
- **WHEN** the selected transfer is actually suspended on a shared provider recovery attempt
- **THEN** Details displays that attempt's ID, generation, stage and optional observed delay with retained progress and honest unknown measurements; ordinary confirmed Cancel remains job-scoped and no frontend timer resubmits, resumes or retries work

#### Scenario: Old recovery replies cannot replace newer terminal or captured facts
- **WHEN** a lower-job-generation waiting/file reply or another job's reply arrives after newer inspection or terminal observations
- **THEN** its captured ID/generation is checked before applying it, newer facts stay in force, terminal failure/completion/cancellation is not revived, and recorded failure inspection does not offer an unsupported failure Retry

#### Scenario: Provider-local references are not globally ordered
- **WHEN** a fresh synchronous observation switches from destination to source recovery with the same provider-scoped attempt number and lower local generation, including within the same job generation/item
- **THEN** the fresh shared observation is displayed without comparing incomparable owners, while job-generation/address/terminal guards remain in force and no provider control is authorized by those read-only facts

### Requirement: Terminal Settings and Help use shared typed state
The TUI SHALL provide Appearance, Keymap, Tools and General settings with search, keyboard navigation, a bounded terminal appearance sample and truthful load/save errors. Existing typed loaders and persistence contracts SHALL be reused without overwriting unrelated frontend preferences. Desktop-only appearance values SHALL be labelled as such and SHALL NOT change terminal row geometry. Keyboard Help SHALL search the live terminal command/binding catalog, support category/unassigned views and details, and return from the corresponding Keymap entry with search/position preserved. Commands SHALL retain execution through the ordinary shared path.

#### Scenario: Theme edit persists without changing desktop density
- **WHEN** the user selects Daylight in terminal Appearance and saving succeeds
- **THEN** the terminal uses the light theme, reopening reads that same persisted ID, and unrelated density/icon values are preserved

#### Scenario: Settings save fails
- **WHEN** an edit cannot be persisted
- **THEN** the relevant section shows the error and retry path, does not claim a saved value, and keeps the last valid state available

#### Scenario: Help reflects a rebound command
- **WHEN** a user changes a supported terminal binding in Keymap and returns to Help
- **THEN** Help and the appropriate shortcut hints reflect the saved binding and preserve the previous help search and position

### Requirement: Terminal network address inspection reflects consumer capability
Network and Server actions SHALL preserve the captured endpoint, pane, tab and route observation. Full canonical addresses and untrusted name/reason/mount fields SHALL remain inspectable through escaped, cell-aware facts at supported minimum geometry, with reachable fixed actions. Where this TUI has no wired text clipboard writer, Copy address SHALL be explicitly disabled with the actionable reason `TUI clipboard writer unavailable`, rather than infer an OS/protocol limitation, launch another application or report false success.

#### Scenario: Disabled Copy address retains the exact target
- **WHEN** the user activates Copy address in this TUI without a wired clipboard writer
- **THEN** the action reports its consumer-specific refusal, retains the exact address and stable captured target for inspection, and changes no jobs, navigation or clipboard

#### Scenario: Minimum facts paging loses no address cells
- **WHEN** a Network action's facts wrap across a 24×6 terminal with long addresses, wide/combining text and control characters
- **THEN** paging uses the actual visible facts height, every full field remains inspectable, controls are escaped before structural wrapping, and action choices remain reachable

### Requirement: Terminal viewer exposes shared search and navigation
The full viewer SHALL expose the existing shared text-search and line/offset navigation capabilities with mode-appropriate labels, validation and no-match/error states. Quick view SHALL retain its separate navigation and ownership contracts. All content reads SHALL remain bounded by the actual viewport.

#### Scenario: Search and goto use real content
- **WHEN** the user searches a viewed text file or enters a valid target line
- **THEN** the shared viewer session moves to the actual match or line and the terminal renders the bounded resulting window

#### Scenario: Invalid navigation preserves content
- **WHEN** a requested target is invalid or a search finds no match
- **THEN** the viewer shows the specific result without losing its last valid content or issuing an unbounded read

### Requirement: Terminal Find exposes complete shared criteria and refinement
The terminal SHALL expose the finalized typed search criteria through keyboard-reachable basic/advanced presentation: resolved scope and provider-qualified roots; name mode/target/case; independent content mode/case/whole-word; entry kind, extension groups, size and modified-date/age bounds; hidden-entry handling, depth and file/folder exclusions. Submission SHALL use the ordinary shared start path and preserve drafts on typed validation failure. Saved and recent criteria SHALL load as drafts without starting a search; save/rename/delete and recent clear/recording controls SHALL use shared persistence/settings and display real errors. Result refinement SHALL use core filtering/sort without another walk, and preview/skipped reasons SHALL be addressed and bounded. A late preview SHALL not replace a newly highlighted hit. Partial, skipped/unknown and failed coverage SHALL remain distinct from complete matches.

#### Scenario: Advanced criteria reach the shared search
- **WHEN** terminal acceptance submits distinct name/content cases, kind/size/depth/exclusion criteria against a nested fixture
- **THEN** shared submitted criteria and exact hit paths match those choices, without a private frontend search or implicit scope change

#### Scenario: Loading saved criteria starts nothing
- **WHEN** the user loads a saved or recent search while another session is active
- **THEN** the complete draft changes while the running session and results remain unchanged until explicit Start, and write/load errors retain useful drafts and prior data

#### Scenario: Refinement and preview keep stable identity
- **WHEN** a result outside the first window is refined, sorted, selected and inspected while new hits arrive
- **THEN** core returns its stable session/hit identity without a second walk, only bounded addressed preview/skipped windows are read, and stale responses cannot replace the newly selected context

### Requirement: Terminal redesign has visual and real-binary acceptance
The redesign SHALL include deterministic cell/style checks and real-binary PTY acceptance using existing harnesses. Captures SHALL record terminal dimensions, color capability, theme, fixture and binary provenance. Acceptance SHALL cover T01–T08 from the design, wide/narrow/minimum geometry, state combinations and errors. Tests SHALL assert domain effects and bounded work; browser mockups SHALL NOT count as terminal runtime evidence.

#### Scenario: File workflow proves the side effect
- **WHEN** acceptance drives copy, conflict resolution and Jobs controls through the release TUI
- **THEN** it verifies exact destination bytes and durable job outcomes in isolated stores, alongside the rendered state

#### Scenario: Visual matrix catches lost selection
- **WHEN** cell/style tests render selected and cursor-selected rows on both active sides in RGB, System, ANSI and colorless interpretations
- **THEN** each state remains distinguishable and layout is verified at 120×36, 80×24, 60×20, 24×6 and unusably small dimensions

### Requirement: Terminal favorites use the completed shared navigation contract
The TUI SHALL expose a search-first Favorites & folders picker through the live hotlist binding and command discovery after workspace-favorites-navigation completes. It SHALL consume core's bounded favorite/folder/completion observations and explicit captured pane/tab intents, with All/Favorites/Recent/Open tabs, exact target inspection, stable selected IDs and visible current/new/other/existing-tab actions. Other-pane actions SHALL preserve source focus/selection. The terminal SHALL use shared record identity, ranking, session recents and quick-key assignments and SHALL NOT maintain its own favorite store or ranking implementation. Terminal-safe action bindings SHALL remain discoverable when a terminal cannot distinguish proposed desktop modifiers.

#### Scenario: Terminal opens the other pane without losing source selection
- **WHEN** the user finds a favorite in the terminal picker and selects Open in other pane
- **THEN** the exact captured destination listing changes while the source folder, focus and selected entries are preserved

#### Scenario: Resize keeps an identifiable selection
- **WHEN** the terminal resizes while searching duplicate-label favorites
- **THEN** query and selected stable ID persist, the distinguishing full target remains inspectable and bounded query sizes follow the new viewport

### Requirement: Terminal favorite management and recovery remain core-owned
The TUI SHALL provide separate save/edit/group/reorder/remove/Undo presentation through shared revision-aware commands, with explicit Save/Cancel and dirty-draft protection. Empty/no-match, limit, missing store, load/save/revision failure, unresolved connection and missing folder states SHALL retain data/drafts and cause-appropriate recovery. Shared sign-in/trust/reconnect SHALL retain the deep-folder and pane intent; disconnected SHALL not imply missing. Existing real-binary PTY acceptance SHALL assert saved IDs/targets after restart, duplicate-label safety, source-state preservation and remote destination contents; browser mockups SHALL not count as terminal evidence.

#### Scenario: Terminal save conflicts with another window
- **WHEN** another process changes a favorite while its terminal editor draft is open
- **THEN** saving the stale draft reports a revision conflict without losing the draft or overwriting the newer store

#### Scenario: Terminal restart uses the same favorite identity
- **WHEN** a favorite is added through the terminal and the binary restarts against the isolated store
- **THEN** the same saved ID/target is returned and activating it reaches the fixture's exact folder contents
