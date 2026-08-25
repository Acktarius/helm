## MODIFIED Requirements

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

The viewer dialog SHALL open large by default (at least 90% of the shell
window in both dimensions on common desktop sizes) and SHALL offer a
maximize/restore control — reachable by button, by Alt+Enter, and by
double-clicking the header — that fills the shell window edge to edge. The
maximized preference SHALL persist through the settings store
(`viewer.maximized_f3`) so the viewer reopens in the state it was last
used. The chrome SHALL be structured as a header (file identity and window
controls), a toolbar (mode selection as a segmented control, the wrap
toggle, and buttons surfacing viewer search and go-to-line), the preview
filling the remaining space, and a status bar carrying the session
metadata and position; styling SHALL use theme tokens only and hold in
both light and dark themes.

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

#### Scenario: Maximize fills the window and persists
- **WHEN** the user toggles maximize (button, Alt+Enter, or header
  double-click), closes the viewer, and opens another file with F3
- **THEN** the dialog fills the shell window edge to edge before closing,
  and the next viewer opens already maximized

#### Scenario: Restore returns to the large default
- **WHEN** a maximized viewer's restore control is activated
- **THEN** the dialog returns to the large default size and the persisted
  preference records the restored state

#### Scenario: Search and go-to-line are discoverable
- **WHEN** the viewer toolbar's search (or go-to-line) button is activated
- **THEN** the same search (or goto) bar opens as the Ctrl+F (or Ctrl+G)
  shortcut produces
