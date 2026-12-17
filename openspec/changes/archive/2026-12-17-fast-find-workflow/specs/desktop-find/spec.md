## MODIFIED Requirements

### Requirement: Find criteria cannot collapse the results viewport
The desktop Find dialog SHALL preserve every existing filter, validation rule and bounded result-window contract. The dialog SHALL provide Search, Advanced and Saved searches main tabs. Wide Search layouts SHALL keep name, content, scope, maximum depth, location, search method and file type visible without expanding sections, beside an independently scrollable result region. Maximum depth SHALL appear immediately after Search scope and before Search in on the left. It SHALL retain the existing unlimited default and root-entries-only meaning of 0, and SHALL NOT contribute to the Advanced option count. Advanced and Saved SHALL scroll independently beside the same visible results on wide layouts and use the full width on narrow layouts. Narrow layouts SHALL provide explicit Criteria/Results navigation with retained drafts and result position. Tab changes SHALL preserve drafts, submitted criteria, result cursor, refinement, sort and scroll position without starting a search. The shared footer SHALL retain Search/Stop and current status on every tab. An active Advanced option count SHALL expose off-page criteria. Name, relative location and aligned metadata SHALL remain readable; full paths SHALL remain inspectable. Invalid drafts SHALL leave the previous successful query and results intact.

#### Scenario: Depth is an everyday scope control
- **WHEN** the user opens Search and sets Maximum depth to 0
- **THEN** the control is directly after Search scope, only root entries are searched, the Advanced option count is unchanged, and invalid depth input is reported on Search

#### Scenario: Advanced has room without losing results
- **WHEN** the user opens Advanced and then returns to Search at 1280×800 or 1024×768 client size
- **THEN** Advanced appears beside the results, all fields and the shared Search action stay reachable, and returning restores the same result viewport and selection

#### Scenario: Keyboard navigation and validation cross pages
- **WHEN** the user navigates main tabs by arrow keys or submits an invalid off-page field
- **THEN** main tabs use one tab stop with arrow/Home/End navigation, and validation reveals and focuses the owning page without replacing results

#### Scenario: Starting from Saved returns to results
- **WHEN** the user submits valid criteria from Saved searches
- **THEN** the search starts and the dialog returns to Search, showing Results on narrow layouts

#### Scenario: Narrow dialog retains both tasks
- **WHEN** available dialog width requires Criteria/Results tabs or text is enlarged
- **THEN** users can edit every criterion and inspect bounded results without document-level horizontal overflow, lost drafts or hidden close/actions

#### Scenario: Edited draft does not relabel results
- **WHEN** the user changes the draft root or pattern without submitting
- **THEN** existing results retain the submitted query's summary and relative-path basis

### Requirement: Desktop Find offers the system index as a search method
The Search page SHALL offer **Search folders**, **Auto** and **Index only**, mapped to `off`, `auto` and `require`. The control SHALL use the configured default and preserve an explicit choice even without a backend. Search folders SHALL skip index probes and troubleshooting. Auto SHALL indicate a direct scan for depth zero or content and a fallback when the index is unavailable. Index only SHALL show availability, freshness and coverage from `Query::FindIndexStatus` and a fix when unavailable. Changing methods SHALL preserve depth and SHALL NOT start a search or count as an Advanced option. Opening the dialog SHALL NOT probe the index more than once per status cache period.

#### Scenario: Unavailable index explains itself
- **WHEN** a user chooses Index only and Everything is not running
- **THEN** the method area explains how to start Everything and the user may select Search folders

#### Scenario: Required method refusal keeps results
- **WHEN** the user submits Index only for an uncovered root
- **THEN** the dialog shows the refusal inline and keeps the previous results and their original label

## ADDED Requirements

### Requirement: Power search remains accessible
Desktop SHALL retain Search, Advanced and Saved searches, visible scope, depth, file type and method, a source indication, and saved criteria summaries. A user SHALL be able to save, update, duplicate or load criteria without starting a search.

#### Scenario: Reload search settings
- **WHEN** a user loads saved criteria
- **THEN** the draft restores the criteria including depth and method and existing results remain available

#### Scenario: Choose depth independently
- **WHEN** a user switches between Auto, folder scan and index only
- **THEN** the chosen maximum depth stays editable and unchanged
