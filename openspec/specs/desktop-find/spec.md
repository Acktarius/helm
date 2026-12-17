# desktop-find Specification

## Purpose
Define how desktop users search by file name and content, refine or preview
results, and reuse saved criteria while keeping their search session intact.

## Requirements

### Requirement: Alt+F7 opens the find panel
Executing `find.start`'s chord SHALL open a find panel containing a query form and a results area. The form SHALL present name pattern, optional content pattern, scope, maximum depth, location prefilled from the active pane with a current-pane refill affordance, and file type on Search. Advanced SHALL provide the full-width matching, entry-kind, size, date and exclusion controls. Invalid input (malformed size/depth, uncompilable regex) SHALL surface inline and refuse to start. Submitting the form SHALL dispatch the shared typed `find.start` criteria; reopening the panel while a find session is live SHALL show that session's current results rather than discarding them. Maximum depth SHALL remain on Search, directly after Search scope, as specified by the criteria-layout requirement.

#### Scenario: Panel opens with prefilled root
- **WHEN** Alt+F7 is pressed with the active pane on a directory
- **THEN** the find panel opens with the root field prefilled to that directory and focus in the name field

#### Scenario: Reopen Current folder after navigating
- **WHEN** Find reopens on a different active directory with Current folder selected, or a pane-relative saved search loads
- **THEN** Search in and the next submission use that directory while earlier results keep their submitted location

#### Scenario: Choose another search location
- **WHEN** the user types a path or chooses a folder with Browse
- **THEN** Find keeps the custom location across reopening until the user changes it, and cancelling Browse leaves the draft unchanged
- **AND** browsing with a custom list appends a folder without replacing its existing entries

#### Scenario: Reopen shows the live session
- **WHEN** a find is still running, the panel was closed without cancel, and Alt+F7 is pressed again
- **THEN** the panel shows the running session's results and progress instead of a blank form

#### Scenario: Advanced filters reach the wire
- **WHEN** the user sets a size range, a modified preset, and a max depth and starts the search
- **THEN** `find.start` is dispatched with `size_min`/`size_max` in bytes, the typed modified criterion, and `max_depth`

#### Scenario: Invalid input refuses to start
- **WHEN** the user enters a malformed size value and submits
- **THEN** the panel shows an inline error and dispatches nothing

### Requirement: Results stream with honest progress
The results area SHALL render hits from bounded find-window queries in a virtualized list, polling while the panel is open and stopping when the session reports complete. Hits SHALL render as columned rows (type icon, entry name with parent path, size, modified) using the panel's formatting conventions; the parent path SHALL be shown relative to the search root when the hit is under it, and a plain substring name pattern SHALL have its matched text highlighted in the entry name. The footer SHALL reflect the enumeration phase truthfully — in progress, failed, or complete — with hit and scanned-entry counts; while a walk runs it SHALL also name the directory currently being listed, and a failed root SHALL be shown as a failure, never as zero results.

#### Scenario: Hits appear while the walk runs
- **WHEN** a find is running over a large tree
- **THEN** hits appear incrementally with a visible in-progress state, and polling stops once the session is complete

#### Scenario: Failure is not an empty result
- **WHEN** the walk fails hard on the root
- **THEN** the panel shows a failure state naming the problem instead of "0 hits"

#### Scenario: Footer reports scanned entries and current directory
- **WHEN** a find is mid-walk
- **THEN** the footer shows the hit count, the scanned-entry count, and the directory currently being listed

#### Scenario: Substring match is highlighted
- **WHEN** hits are listed for a plain substring pattern
- **THEN** the matched text in each entry name is visually highlighted

### Requirement: Jump, show in pane, hide and discard act through core commands
Enter on a highlighted hit SHALL dispatch `find.jump` for that hit, close the panel after success, and focus the active pane on the jumped-to entry. The **Show in pane** action SHALL dispatch `find.feed_to_listbox` and close after success. While a session is running, the search control SHALL become **Stop search**, dispatching `find.stop` while retaining queryable partial results. Close, the header X, Escape and repeated Alt+F7 SHALL hide the desktop dialog without cancelling the session; nested input surfaces SHALL consume Escape first. An explicit **Discard search** action SHALL dispatch `find.cancel` and explain that it removes the workspace search and fed views. Failed dispatch SHALL retain the dialog and report the error. The panel SHALL register in the overlay suppression set. A fed pane SHALL show dedicated search chrome naming its mode and submitted query, plus a directly reachable **Close results** action. While fed, the pane SHALL replace its folder breadcrumbs with a "Find results: <query> in <root>" heading, name each row's file in the Name column and its folder (relative to the search root it was found under) in a separate Location column, and keep sort headers and row checkboxes live; only the quick filter and Refresh are off, with a reason that names Close results.

#### Scenario: Enter jumps to the hit
- **WHEN** the user highlights a hit and presses Enter
- **THEN** `find.jump` is dispatched with that hit's index, the panel closes after success, and a fresh query confirms the pane cursor sits on the hit

#### Scenario: Stop keeps partial results
- **WHEN** the user stops a running find
- **THEN** `find.stop` is dispatched and gathered hits remain listed and jumpable with a Stopped status

#### Scenario: Escape hides a running find
- **WHEN** Escape is pressed while the walk is running and no nested surface owns it
- **THEN** the dialog hides, the search remains queryable, and workspace status offers Reopen and Stop

#### Scenario: Explicit discard removes the session
- **WHEN** the user chooses Discard search
- **THEN** the UI explains its workspace scope, dispatches `find.cancel`, and only reports discarded results after successful completion

#### Scenario: Fed pane is badged
- **WHEN** feed-to-listbox has run
- **THEN** the pane shows Find results with the submitted query summary and Close results, and its breadcrumb row reads "Find results: <query> in <root>" instead of the folder underneath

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

### Requirement: Desktop results have a direct pane-local exit
Fed results SHALL expose a labelled Close results button that dispatches `find.close_results` with the clicked pane's captured TabId. Narrow splits SHALL retain an accessible Close find results control and keyboard action-menu access. It SHALL be separate from tab closure. The desktop SHALL refresh resulting chrome, window and relevant quick view after success while retaining the underlying tab viewport with normal clamping. Failure SHALL keep honest visible state and an actionable local error. The command SHALL be discoverable in Commands/Help.

#### Scenario: Close returns to the folder
- **WHEN** the user activates Close results in a fed pane
- **THEN** that exact tab returns to normal directory chrome and listing with its surviving cursor/selection/filter/sort/history and viewport, while the shared search remains queryable

#### Scenario: Inactive pane can close its own results
- **WHEN** the user clicks the inactive pane's Close results control and focus or tabs change before dispatch completes
- **THEN** only the captured live tab is addressed, active-pane focus is not changed by the close command, and a missing tab yields an error without retargeting

### Requirement: Desktop find has honest state and visual acceptance
Ready, searching, stopped, complete, no-match, failed and stale-result states SHALL be distinct. Background searching SHALL offer Reopen/Stop using authoritative state and bounded metadata without polling hidden full result windows. The redesign SHALL be verified through the existing native harness for query, Advanced, stop/hide/reopen, jump, feed and close-results paths, including Daylight/Night, compact layouts and keyboard focus. Mockups SHALL NOT count as runtime evidence.

#### Scenario: Reopen a stopped search
- **WHEN** a stopped search is hidden and reopened
- **THEN** its retained hits are labelled Stopped, not a completed full search

#### Scenario: Failed refresh retains labelled useful context
- **WHEN** refreshing prior results fails
- **THEN** prior rows are labelled stale with a retry action, and the UI does not present them as a fresh successful search

### Requirement: Advanced search remains understandable and reusable
The dialog SHALL offer explicit matching modes and field-scoped flags, current/both/selected/custom locations, extension type groups, file/folder exclusions, hidden handling, date ranges/age and negative content rules. Selected-folder scope SHALL be unavailable with a reason when no folders are selected. Defaults SHALL preserve legacy behavior. Saved/recent criteria SHALL be accessible without replacing results; load SHALL only populate the draft. Save/rename/delete/reset and history clear/disable SHALL report actual outcomes. Invalid fields SHALL receive linked errors and focus without losing useful results. Active criteria SHALL be summarized from the submitted query, separately from changed drafts.

#### Scenario: Loading a preset is safe on a remote location
- **WHEN** a user loads criteria containing a remote root
- **THEN** the draft shows that root and any unavailability, but no search starts until explicit submission

#### Scenario: Conflicting size or date bounds
- **WHEN** the draft has reversed bounds and the user searches
- **THEN** the invalid field is identified and focused, and existing results keep their submitted label and identity

### Requirement: Collected matches can be narrowed and inspected
The dialog SHALL offer result name/path refinement, discovery/name/size/modified sorts and optional F3 context using bounded core queries, never frontend-only filtering of one page. It SHALL distinguish filtered and collected counts, preserve hit identity/focus and label incomplete coverage with paged reason details. Preview SHALL retain useful result space, full-path access and nested Escape ownership. Show in pane SHALL make its all-collected-matches scope discoverable; the fed pane then supports selection, sorting and batch file operations on the hits.

#### Scenario: No collected matches satisfy refinement
- **WHEN** a result filter hides all collected hits
- **THEN** the UI offers Clear result filter and retains the original search session and total count

#### Scenario: Preview closes before the search dialog
- **WHEN** text context is open and Escape is pressed
- **THEN** only the preview closes and focus returns to its trigger with search/results intact

### Requirement: Desktop Find dialog exposes Search archives and archive coverage
The desktop Find Files dialog SHALL expose a "Search archives" checkbox bound to `FindCriteria.search_archives`, and when archive search ran with skipped, encrypted, corrupt, or truncated archives, the dialog and results summary SHALL display the truthful archive coverage notice.

#### Scenario: Search archives toggle persists in reusable criteria
- **WHEN** the user enables "Search archives", hides the Find dialog with `Esc`, and reopens it with `Alt+F7`
- **THEN** the "Search archives" state and its archive coverage summary are preserved from core

### Requirement: Desktop Find offers the system index as a search method
The Search page SHALL offer **Search folders**, **Auto** and **Index only**, mapped to `off`, `auto` and `require`. The control SHALL use the configured default and preserve an explicit choice even without a backend. Search folders SHALL skip index probes and troubleshooting. Auto SHALL indicate a direct scan for depth zero or content and a fallback when the index is unavailable. Index only SHALL show availability, freshness and coverage from `Query::FindIndexStatus` and a fix when unavailable. Changing methods SHALL preserve depth and SHALL NOT start a search or count as an Advanced option. Opening the dialog SHALL NOT probe the index more than once per status cache period.

#### Scenario: Unavailable index explains itself
- **WHEN** a user chooses Index only and Everything is not running
- **THEN** the method area explains how to start Everything and the user may select Search folders

#### Scenario: Required method refusal keeps results
- **WHEN** the user submits Index only for an uncovered root
- **THEN** the dialog shows the refusal inline and keeps the previous results and their original label

### Requirement: Desktop results show the index source and a folder-search retry
When any root was index-answered, the results footer and the fed pane's search chrome SHALL name the source, for example "From the Everything index · live" or "From the locate index · updated 30 h ago". They SHALL also list the backend's omissions, the stale-entry count when non-zero, and partial coverage when the limit was reached. Roots that fell back SHALL show their reason ("Searched folders: Everything is not running"). A **Search folders instead** action SHALL submit the same criteria with `index: off`. An index-answered search SHALL NOT be presented with the complete-folder-search state.

#### Scenario: Index answer is labelled
- **WHEN** a search is answered from the index
- **THEN** the footer names the backend and freshness, and the completed state is distinct from a complete folder search

#### Scenario: Search folders instead re-runs as a walk
- **WHEN** the user activates Search folders instead on index-answered results
- **THEN** `find.start` is dispatched with the submitted criteria and `index: off`, and the new results are labelled as a folder search

### Requirement: Power search remains accessible
Desktop SHALL retain Search, Advanced and Saved searches, visible scope, depth, file type and method, a source indication, and saved criteria summaries. A user SHALL be able to save, update, duplicate or load criteria without starting a search.

#### Scenario: Reload search settings
- **WHEN** a user loads saved criteria
- **THEN** the draft restores the criteria including depth and method and existing results remain available

#### Scenario: Choose depth independently
- **WHEN** a user switches between Auto, folder scan and index only
- **THEN** the chosen maximum depth stays editable and unchanged

### Requirement: Find uses explicit history and scannable results
The desktop SHALL preserve Search, Advanced and Saved searches and the split layout. A fresh Find SHALL focus File name with a thin blue outline, request no browser autocomplete and show history only on request. Selecting history SHALL populate the draft without submitting. The bounded results list SHALL emphasize names above locations with file type cues, aligned sizes and modification dates, readable selection, and highlighted matches and available content excerpts. Sort, refine, source, preview and folder recheck SHALL remain accessible.

#### Scenario: Focus and recall
- **WHEN** a user opens a fresh Find and requests history
- **THEN** the focused name field initially has no suggestions and the explicit history control exposes recent searches or the history opt-in

#### Scenario: Compare submitted matches
- **WHEN** the user inspects a page of results and edits the draft
- **THEN** rows keep their submitted match context and selection until another search runs

### Requirement: Visible Find progress and duration
Find SHALL show elapsed time for the submitted search and keep its final duration with the outcome. It SHALL distinguish files processed from hits, label provisional totals and limit remaining-time estimates to known work.

#### Scenario: More folders remain
- **WHEN** the search is still discovering files
- **THEN** the display identifies the discovered count as provisional and does not claim a whole-search percentage

#### Scenario: No hits
- **WHEN** a search finishes without matches
- **THEN** the no-match status includes its duration
