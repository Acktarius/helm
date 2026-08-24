## ADDED Requirements

### Requirement: F3 and Ctrl+Q share text search and goto presentation

The desktop SHALL render one shared search/goto surface for the F3 and Ctrl+Q
preview mounts. It SHALL accept a literal needle and Match case choice, present
searching/found/not-found/failed status honestly, mark bounded window matches,
distinguish the active match, and scroll once to each new core navigation
revision. It MUST NOT scan content locally or present a result from a stale
session/search generation.

#### Scenario: F3 search lands and highlights through core
- **WHEN** the F3 viewer opens search, submits a needle, and core lands a match
- **THEN** the shared preview requests the target's bounded window, scrolls to the exact line, and marks the matching text

#### Scenario: Previous and next use the shared command path
- **WHEN** the user activates next or previous from either search surface
- **THEN** the desktop dispatches the corresponding registered command and presents only the landed core result

#### Scenario: Goto-line lands once
- **WHEN** a valid one-based line is submitted through Ctrl+G
- **THEN** the target preview consumes the new navigation revision once, scrolls to that line, and does not enter a request loop

#### Scenario: Search failure retains the last good window
- **WHEN** a background provider failure settles after content was already visible
- **THEN** the viewer shows the typed failure while retaining and marking the prior window stale rather than blanking it

### Requirement: Viewer search shortcuts preserve each surface's focus contract

While F3 is modal, Ctrl+F SHALL open and focus search. While quick view is
enabled, Ctrl+Shift+F SHALL dispatch `view.quick_search_open` and focus search
only after success; Ctrl+F SHALL continue to focus the active pane filter.
Ctrl+G SHALL open goto-line on both surfaces. Within search, Enter SHALL move
next, Shift+Enter previous, and Esc SHALL close search and restore focus to the
F3 scroller or active pane as appropriate.

#### Scenario: Quick-view Ctrl+F still filters the pane
- **WHEN** quick view is visible and Ctrl+F is pressed
- **THEN** the active pane's filter receives focus and quick-view search stays closed

#### Scenario: Quick-view search entry is keyboard complete
- **WHEN** Ctrl+Shift+F succeeds, the user types a needle, presses Enter, then Esc
- **THEN** search starts through core, the landed match is shown, and focus returns to the active pane

#### Scenario: Quick-view retarget keeps draft but does not auto-scan
- **WHEN** the active pane cursor moves to another file while quick-view search is open
- **THEN** the typed needle and Match case choice remain, the old result clears, and no new scan starts until the user requests one

