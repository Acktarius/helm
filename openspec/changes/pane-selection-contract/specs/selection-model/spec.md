## ADDED Requirements

### Requirement: Whole-selection summaries are independent of rendered windows

Core SHALL return exact selected and hidden-selected counts, known selected bytes and an unknown-size item count for the active tab. Summaries SHALL include valid marks outside the rendered window and filtered-out marks. Unknown directory sizes MUST NOT be represented as zero-byte totals. Repeated unchanged summary queries SHALL use maintained aggregates or revision-keyed cached results without walking the selected set again. Synthetic parent entries SHALL be excluded.

#### Scenario: Large selection survives window changes
- **WHEN** 10,000 files are selected and the frontend scrolls, resizes and re-queries different bounded windows
- **THEN** the selected count remains 10,000 and known bytes match all selected files without transferring their full listing or IDs

#### Scenario: Filtered and unknown entries stay truthful
- **WHEN** a filter hides marked entries and some selected directories lack cached sizes
- **THEN** hidden marks remain counted, hidden count is explicit and the summary identifies unknown sizes

#### Scenario: Repeated reads do bounded work
- **WHEN** the same selection summary is queried repeatedly without a relevant revision change
- **THEN** instrumented work counts show no repeated full-selection traversal

### Requirement: Keyboard ranges use a core-owned persistent anchor

Core SHALL support inclusive anchored Shift+Up/Down/PageUp/PageDown/Home/End ranges in current visible order. Reversal SHALL contract the range around its original anchor; Ctrl+Shift SHALL add the range to the selection captured before the gesture. Non-additive ranges SHALL replace visible marks while preserving hidden marks. Plain cursor movement, pointer selection, or sort/filter/session changes SHALL end the range session. Page steps SHALL use current viewport capacity, clamp at boundaries and omit synthetic parent rows from marks. Source/epoch resolution SHALL be atomic and stale intent SHALL mutate nothing.

#### Scenario: Extend and reverse offscreen
- **WHEN** Shift+Down is followed by Shift+PageDown and then Shift+PageUp
- **THEN** the range remains anchored to the original current item and contracts using the current page step, including offscreen entries

#### Scenario: Additive range preserves earlier marks
- **WHEN** Ctrl+Shift navigation starts with independent marks
- **THEN** the inclusive range is added to the pre-gesture marks and reversing does not erase those marks

#### Scenario: Empty or changed view refuses stale indices
- **WHEN** the view is empty or a sort/filter/rescan invalidates a pending range intent
- **THEN** no unrelated entry is selected and the next valid gesture establishes a fresh anchor

### Requirement: Context selection matches the pointed target

Opening an item context menu SHALL resolve the target under a coherent source identity/generation snapshot in core and place its cursor. If the item is marked, core SHALL retain all marks. If it is unmarked, core SHALL replace all marks, including hidden marks, with that item alone. The action scope SHALL be captured and displayed before execution. A stale target or changed selection/context while the menu is open SHALL close or refuse the action without submitting work. Keyboard context-menu invocation SHALL apply the same rule to the current row; synthetic parent rows SHALL expose only applicable navigation/folder actions and SHALL never become marked.

#### Scenario: Marked target retains the batch
- **WHEN** alpha and charlie are marked and charlie is right-clicked
- **THEN** the menu identifies two selected items and Copy acts on exactly alpha and charlie

#### Scenario: Unmarked target becomes the sole target
- **WHEN** alpha and a filtered-out charlie are marked and unmarked echo is right-clicked
- **THEN** only echo remains marked and the resulting Copy affects echo alone

#### Scenario: Stale menu cannot operate on replacement
- **WHEN** the listing session, target or selection changes before the menu action is chosen
- **THEN** the old action closes or refuses without affecting the replacement or newer selected set
