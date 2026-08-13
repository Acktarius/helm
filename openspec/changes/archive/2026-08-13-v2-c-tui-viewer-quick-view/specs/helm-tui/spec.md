## ADDED Requirements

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
