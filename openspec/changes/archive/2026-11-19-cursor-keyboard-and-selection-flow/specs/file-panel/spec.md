## ADDED Requirements

### Requirement: Empty folders retain their navigation row
An empty non-root directory SHALL retain its core parent row and render the empty-folder hint beneath it. A root without a parent SHALL remain a truthful empty state. The row SHALL use ordinary navigation and SHALL NOT become selectable.

#### Scenario: An empty child remains navigable
- **WHEN** an empty non-root folder completes reading
- **THEN** the parent row remains visible and usable above the empty hint

### Requirement: Quick-filter results are reachable directly from the input
Enter or Down in the quick-filter input SHALL commit the latest draft and focus that pane's results with a useful cursor, without activating the current file. Escape from the results SHALL clear the active filter. Filter commit/refusal SHALL remain tab-bound and stale completion SHALL NOT steal another pane's focus.

#### Scenario: Enter reaches the only result
- **WHEN** a filter has one matching file and Enter is pressed in its input
- **THEN** focus moves to the list on that file, the filter remains applied, and no file opens

#### Scenario: Results Escape clears the filter
- **WHEN** Escape is pressed in a list with an active quick filter
- **THEN** the filter clears and focus remains on the list without a chord error

### Requirement: Pending pointer and selection feedback stays bounded and reversible
The desktop SHALL give immediate cursor/mark feedback for click, toggle and keyboard range input using only the rendered window and bounded pending intent. Preview state SHALL NOT authorize operations. Core results SHALL reconcile it in order; refusal, stale sources, view changes and disposal SHALL discard it without leaving false marks or cursor outlines.

#### Scenario: Input waits for core
- **WHEN** a click or selection command is pending
- **THEN** the affected rendered rows show its predicted feedback without copying the full selection

#### Scenario: Pending input is refused or superseded
- **WHEN** core refuses input or its listing source changes before acknowledgement
- **THEN** the corresponding preview is removed and authoritative rows determine the display

### Requirement: Rename captures the core cursor after queued input
Opening an inline rename from the cursor SHALL capture its target through the shared command gateway after earlier cursor input. The capture SHALL use bounded core observations, preserve source/generation/cursor identity, and abort if the originating pane/tab or observed view changes. A cached rendered cursor or display preview SHALL NOT choose the rename target. Explicit context-menu targets SHALL retain their captured scope.

#### Scenario: Click immediately followed by Rename
- **WHEN** a row click is pending and Rename is pressed before the rendered core cursor updates
- **THEN** the editor opens on the clicked row confirmed by core rather than the previously rendered cursor row

#### Scenario: A fresh capture becomes stale
- **WHEN** the cursor, source, generation or originating pane/tab changes during capture
- **THEN** the editor does not silently adopt a replacement target
