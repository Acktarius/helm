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

#### Scenario: Destructive decision remains readable
- **WHEN** a confirmation includes long targets or a permanent-delete subset
- **THEN** its full reason is inspectable, actions remain reachable, the existing y/n behavior is retained, and Enter on initial focus cannot authorize destruction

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

#### Scenario: Details fetch only visible work
- **WHEN** the user opens one job's details and pages outcomes
- **THEN** only bounded windows for that job are requested, terminal failures stay terminal, and no frontend estimates are substituted for missing measurements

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

### Requirement: Terminal viewer exposes shared search and navigation
The full viewer SHALL expose the existing shared text-search and line/offset navigation capabilities with mode-appropriate labels, validation and no-match/error states. Quick view SHALL retain its separate navigation and ownership contracts. All content reads SHALL remain bounded by the actual viewport.

#### Scenario: Search and goto use real content
- **WHEN** the user searches a viewed text file or enters a valid target line
- **THEN** the shared viewer session moves to the actual match or line and the terminal renders the bounded resulting window

#### Scenario: Invalid navigation preserves content
- **WHEN** a requested target is invalid or a search finds no match
- **THEN** the viewer shows the specific result without losing its last valid content or issuing an unbounded read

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
