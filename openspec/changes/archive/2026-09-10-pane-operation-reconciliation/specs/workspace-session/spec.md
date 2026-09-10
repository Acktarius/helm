## ADDED Requirements

### Requirement: Operation intent preserves useful cursor continuity

Core SHALL capture the originating tab/listing, source scope, cursor position and user interaction revision at operation submission. Completion SHALL retain a surviving current item; when the current item is removed, it SHALL choose the surviving row at its former ordered position, otherwise the preceding survivor. If only a synthetic parent remains it SHALL be a valid cursor fallback, while a truly empty listing SHALL have no invented cursor and SHALL retain pane keyboard focus. Successful rename SHALL follow its validated destination identity into the new sort position. Newer user cursor/sort/filter/navigation changes SHALL take precedence; reconciliation SHALL NOT activate a different pane or tab. Identity resolution after rescans SHALL preserve epoch safety.

#### Scenario: Removing the tail keeps nearby focus
- **WHEN** the last two rows are moved out of six rows while the current row is in that tail
- **THEN** the last surviving row becomes current and the next Down does not restart at the first row

#### Scenario: Rename follows the new position
- **WHEN** the current item is successfully renamed and moves in the sorted order
- **THEN** the renamed item remains current at its new position

#### Scenario: Background completion does not steal focus
- **WHEN** the user changes tab, pane or cursor while work runs
- **THEN** completion updates outcomes without moving the user back

#### Scenario: Removal empties a root
- **WHEN** the last real item in a root without a parent row is deleted
- **THEN** the pane retains keyboard focus with no current item
