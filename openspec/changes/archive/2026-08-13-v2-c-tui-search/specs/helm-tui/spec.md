## ADDED Requirements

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

#### Scenario: Feed selects compatible hits through core
- **WHEN** the user presses `f` with an active find session
- **THEN** the TUI dispatches `find.feed_to_listbox` and returns to panes showing the resulting core-owned same-directory selection only after success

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
