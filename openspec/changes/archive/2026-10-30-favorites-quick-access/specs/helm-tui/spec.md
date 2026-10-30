## ADDED Requirements

### Requirement: The TUI presents the shared Favorites quick menu
The TUI SHALL open a compact quick menu when the quick-menu command executes, whether from the command palette or a user binding (it has no default chord). The menu SHALL be anchored to the active pane's header and built only from core's quick-menu view: the same sections, cap, More count, slot map and dedupe. It SHALL use order 9's menu and focus conventions. Up/Down, Home/End and Enter SHALL navigate and activate. Digits 1–9 SHALL open slotted favorites. Other printable characters SHALL only move focus. Escape SHALL close without running a workspace command. More SHALL open order 9's Favorites picker for the same captured pane. The TUI SHALL NOT keep its own favorites list, ordering or cap. Resizing SHALL preserve the focused item identity or close the menu cleanly if it cannot fit.

#### Scenario: Palette opens the quick menu and a digit navigates
- **WHEN** the user runs the quick-menu command from Ctrl+P and presses 2, which is assigned to favorite `Logs`
- **THEN** the active pane navigates to `Logs` and the real PTY listing shows its contents

#### Scenario: Terminal and desktop show the same model
- **WHEN** the same store and session recents are queried by the TUI menu and by helm-cli
- **THEN** both present identical section order, rows, counts and slot digits

### Requirement: The TUI shows saved-folder state and favorite chords
The TUI pane header SHALL show the core saved-folder state as a star marker and the favorite label, following order 9's glyph fallback and truncation rules, and SHALL hide the label before hiding path information when narrow. Showing this state SHALL NOT change any binding or entrance behavior. Terminal Keyboard Help SHALL list favorite chords with their labels or missing/unavailable states from the shared command listing. A favorite chord pressed in the TUI SHALL navigate through the shared command, not open the picker. Favorite chords that the terminal composition displaces or that the terminal cannot deliver SHALL be identified in terminal help, not silently omitted.

#### Scenario: Saved folder is marked in the header
- **WHEN** the left pane shows a folder saved as `Helm` in an 80-column terminal
- **THEN** the left header shows the star marker with a truncated `Helm` label, and navigating to an unsaved folder removes it

#### Scenario: Favorite chord works in the terminal
- **WHEN** `Alt+Shift+H` is bound to favorite `Helm` in the shared overrides file and pressed in the TUI
- **THEN** the active pane opens `Helm` without showing the picker, and terminal help lists `Alt+Shift+H → Helm`
