## MODIFIED Requirements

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

Clicking anywhere in the quick-view pane SHALL focus the preview and mark
the pane visually selected using the existing active-pane treatment. While
the preview is focused, ArrowUp/ArrowDown, PageUp/PageDown, Home/End, and
Space SHALL scroll the preview instead of moving the active pane's cursor;
the core active pane SHALL NOT change. Pressing Esc or Tab while the
preview is focused SHALL return the keyboard to the active pane rows
without switching panes, and clicking a file panel SHALL route the normal
pointer plan (which may switch panes) and return the keyboard to the
listing. Toggling quick-view off while the preview is focused SHALL return
the keyboard to the active pane rows.

#### Scenario: Quick-view follows cursor movement
- **WHEN** quick-view is enabled and the user moves the cursor to another file
- **THEN** the inactive pane re-queries and shows the new file's first window without stealing focus or suppressing chords

#### Scenario: Toggle off restores the panel
- **WHEN** Ctrl+Q is pressed while quick-view is enabled
- **THEN** the inactive pane returns to its normal listing view

#### Scenario: Preview scrolls without stealing the keyboard
- **WHEN** quick-view is enabled, the preview is not focused, and the user
  wheel-scrolls over the preview then presses Down
- **THEN** the preview shows a deeper window, and Down moves the active
  pane's cursor (which then re-targets the preview)

#### Scenario: Held-arrow burst coalesces reloads
- **WHEN** quick-view is enabled and the active-pane cursor is held moving
  across many files
- **THEN** the preview settles on the final file without ever presenting an
  earlier file's window after a later file's window

#### Scenario: Click focuses the preview and keys scroll it
- **WHEN** the user clicks the quick-view pane and presses PageDown
- **THEN** the pane shows as selected, the preview scrolls a page deeper,
  and the active pane's cursor has not moved

#### Scenario: Esc and Tab return the keyboard to the panel
- **WHEN** the quick-view preview is focused and the user presses Esc (or
  Tab)
- **THEN** keyboard focus returns to the active pane rows, the active side
  is unchanged, and a subsequent Down moves the panel cursor

#### Scenario: Clicking a listing leaves the focused preview
- **WHEN** the quick-view preview is focused and the user clicks a row in a
  file panel
- **THEN** the normal pointer plan runs for that click and subsequent
  navigation keys drive the listing, not the preview

## ADDED Requirements

### Requirement: Document types present an info card instead of a hex dump

The preview surface SHALL present an info card — document type label, file
name, and size — instead of hex rows when a view answer reports a detected
document kind and the session's mode was auto-resolved, in both the F3
viewer and quick view. The card SHALL offer an "Open in system viewer"
action that dispatches `file.open_system` for the viewed path, and the card
SHALL NOT trigger any additional content reads beyond the session's normal
open. Explicitly setting hex mode SHALL still show the hex dump for the
same file.

#### Scenario: PDF shows the card with a working open action

- **WHEN** quick view targets a `.pdf` file
- **THEN** the preview shows a document card naming the PDF type and size
  with an "Open in system viewer" action wired to `file.open_system`, and
  no hex rows

#### Scenario: Explicit hex still wins

- **WHEN** a document-kind file is open and `view.set_mode` selects hex
- **THEN** the preview shows hex rows for that file
