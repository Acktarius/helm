# desktop-viewer Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: F3 opens a viewer window over the active cursor file
The desktop shell SHALL render a modal viewer when `view.open` executes: text mode shows
lines from bounded wire-query windows with virtualized scrolling; hex mode shows
offset/hex/ascii rows the same way; image mode shows the decoded preview when core
provides one and an explicit too-large state otherwise. The viewer SHALL never request
the whole file: every read is a bounded window, so a multi-gigabyte file stays within
the viewer's memory discipline. Session metadata (path, resolved mode, encoding, size)
SHALL be visible.

#### Scenario: Text file opens on F3
- **WHEN** the cursor is on a text file and F3 is pressed
- **THEN** the viewer window opens showing the first text window with the file's path and resolved mode, and scrolling requests further bounded windows

#### Scenario: Huge file stays bounded
- **WHEN** the viewer scrolls through a file larger than memory would allow to load whole
- **THEN** only bounded windows are requested and the interface remains responsive with honest loading states

#### Scenario: Image preview honesty
- **WHEN** the viewed file is an image exceeding the preview cap
- **THEN** the viewer shows format and dimensions with an explicit too-large-for-preview state instead of a broken or empty image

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
While quick-view is enabled, the inactive pane SHALL render the quick-view session's
first content window with session metadata, updating when the cursor moves (core keeps
the session synced). Workspace chords SHALL remain live — quick-view is not a modal
surface. Toggling Ctrl+Q again SHALL restore the normal panel.

#### Scenario: Quick-view follows cursor movement
- **WHEN** quick-view is enabled and the user moves the cursor to another file
- **THEN** the inactive pane re-queries and shows the new file's first window without stealing focus or suppressing chords

#### Scenario: Toggle off restores the panel
- **WHEN** Ctrl+Q is pressed while quick-view is enabled
- **THEN** the inactive pane returns to its normal listing view

