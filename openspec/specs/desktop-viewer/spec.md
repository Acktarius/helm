# desktop-viewer Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: F3 opens a viewer window over the active cursor file

The desktop shell SHALL render a modal viewer when `view.open` executes,
presenting the file through the shared file-preview surface: text mode shows
lines in a virtualized scroller whose scrollbar represents the file (the
indexed prefix while text indexing is incomplete, exact totals for hex), and
scrolling requests further bounded windows — no paging buttons. Hex mode
shows offset/hex/ascii rows the same way; image mode shows the decoded
preview when core provides one and an explicit too-large state otherwise.
The viewer SHALL never request the whole file: every read is a bounded
window, so a multi-gigabyte file stays within the viewer's memory
discipline. Session metadata (path, resolved mode, encoding, size) SHALL be
visible, together with the window's position in the file as a percentage
derived from the reported window byte position. Text SHALL be selectable,
a wrap toggle SHALL be available in text mode, and core-provided syntax
spans SHALL render with theme-token styling in both light and dark themes.

While a window fetch is in flight, at most one fetch SHALL be outstanding
with at most one queued rerun that re-reads the scroll position when it
runs, and a landed window from a superseded session, mode, or path MUST NOT
be presented.

#### Scenario: Text file opens on F3
- **WHEN** the cursor is on a text file and F3 is pressed
- **THEN** the viewer window opens showing the first text window with the file's path and resolved mode, and scrolling requests further bounded windows

#### Scenario: Huge file stays bounded
- **WHEN** the viewer scrolls through a file larger than memory would allow to load whole
- **THEN** only bounded windows are requested and the interface remains responsive with honest loading states

#### Scenario: Image preview honesty
- **WHEN** the viewed file is an image exceeding the preview cap
- **THEN** the viewer shows format and dimensions with an explicit too-large-for-preview state instead of a broken or empty image

#### Scenario: Scrollbar-driven deep read
- **WHEN** the user drags the viewer's scrollbar deep into a large text file
- **THEN** the window for that position is fetched and rendered, the
  position percentage reflects the window's byte position, and no
  intermediate stale window is presented after the target window lands

#### Scenario: Syntax spans render
- **WHEN** a source file whose extension core recognizes is viewed in text
  mode
- **THEN** keyword, comment, and string spans from the wire render with
  distinct theme-token styling, and unmarked text renders plain

### Requirement: Viewer mode switching and navigation use the core commands
Mode changes SHALL dispatch `view.set_mode` and re-query; goto SHALL dispatch
`view.goto`; closing (F3 again, Esc, or the close affordance) SHALL dispatch
`view.close` and return focus to the originating pane. The viewer SHALL register in the
overlay suppression set so workspace chords do not leak while it is open.

#### Scenario: Switch to hex
- **WHEN** the user switches the open viewer to hex mode
- **THEN** `view.set_mode` is dispatched and the window re-renders as hex rows from a fresh query

#### Scenario: Close restores focus
- **WHEN** the viewer is closed with Esc
- **THEN** `view.close` is dispatched, the dialog closes through its single close path, and keyboard focus returns to the active pane

### Requirement: Ctrl+Q quick-view renders in the inactive pane

While quick-view is enabled, the inactive pane SHALL render the quick-view
session through the same shared file-preview surface as the F3 viewer —
virtualized scrolling, syntax spans, wrap toggle, selectable text, honest
states, and position percentage — with pane-appropriate chrome (name, size,
mode, position). The mouse wheel over the preview SHALL scroll the preview
without moving keyboard focus; workspace chords SHALL remain live —
quick-view is not a modal surface. Cursor-follow reloads SHALL be coalesced
(a trailing debounce) so a held-key movement burst produces a bounded number
of reloads, and a stale cursor target's window MUST NOT be presented after a
newer target's window. Toggling Ctrl+Q again SHALL restore the normal panel.

#### Scenario: Quick-view follows cursor movement
- **WHEN** quick-view is enabled and the user moves the cursor to another file
- **THEN** the inactive pane re-queries and shows the new file's first window without stealing focus or suppressing chords

#### Scenario: Toggle off restores the panel
- **WHEN** Ctrl+Q is pressed while quick-view is enabled
- **THEN** the inactive pane returns to its normal listing view

#### Scenario: Preview scrolls without stealing the keyboard
- **WHEN** quick-view is enabled and the user wheel-scrolls over the preview
  then presses Down
- **THEN** the preview shows a deeper window, and Down moves the active
  pane's cursor (which then re-targets the preview)

#### Scenario: Held-arrow burst coalesces reloads
- **WHEN** quick-view is enabled and the active-pane cursor is held moving
  across many files
- **THEN** the preview settles on the final file without ever presenting an
  earlier file's window after a later file's window

