## ADDED Requirements

### Requirement: File rows expose live-registry context actions
The desktop SHALL expose a compact context menu for the file row under the pointer and
for the core cursor through Shift+F10. The menu MUST use an ordered desktop-owned roster
of existing row-action command ids while deriving each visible title and shortcut hint
from the current `Query::Commands` result. Missing registry commands MUST be omitted;
unbound commands SHALL remain visible without a shortcut hint.

#### Scenario: Pointer opens actions for its row
- **WHEN** the user right-clicks a file row that is not the current cursor
- **THEN** that row becomes the core cursor before the context menu opens
- **AND** the menu presents the registered common actions for that row

#### Scenario: Rebinding changes the menu hint
- **WHEN** a roster command has been rebound in the active keymap
- **THEN** the context menu displays the current registry binding rather than a hardcoded shortcut

#### Scenario: Missing and unbound commands degrade honestly
- **WHEN** a roster command is absent or has no active binding
- **THEN** an absent command is omitted and an unbound command is shown without a shortcut hint

### Requirement: Context menu interaction matches desktop menu conventions
The file context menu SHALL remain within the viewport, SHALL NOT be clipped by the file
scroller, and MUST support pointer activation plus Arrow Up/Down, Home/End, Enter/Space,
Escape, and Shift+F10. It MUST expose menu/menuitem semantics, close on activation,
outside pointer press, focus departure, scroll, or pane/tab change, and return focus to
the originating file list when dismissed by keyboard.

#### Scenario: Keyboard menu round trip
- **WHEN** focus is on a file list and the user presses Shift+F10, moves with arrow keys, and presses Escape
- **THEN** the menu opens at the core cursor, exposes menu semantics, wraps focus among actions, closes, and restores focus to that file list

#### Scenario: Edge opening stays visible
- **WHEN** the user opens the menu on a row near any viewport edge
- **THEN** the entire measured menu is positioned inside the viewport inset
