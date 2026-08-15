# find-files delta — feed results pane + walk progress

## MODIFIED Requirements

### Requirement: Jump and feed-to-listbox
The system SHALL support jumping from a result to the hit's location in the active pane (navigate to parent directory and place cursor on the file when present). The system SHALL support feed-to-listbox: the active tab enters a **find-results mode** — a flat virtual listing of all hits served through the ordinary bounded window query, overlaying the tab's real directory session, which MUST stay alive underneath. In find-results mode: cursor movement and path-producing reads (`chosen_paths`, cursor path) SHALL resolve against the find hit table (full paths, no basename join); entering a directory hit SHALL navigate into it; entering a file hit SHALL behave like jump; any navigation SHALL exit the mode back to the underlying directory. Selection, sort, and quick-filter commands SHALL be no-ops over the overlay (the listing beneath is never contaminated). A fed tab SHALL persist as its real directory. `find.feed_to_listbox` without a live session SHALL report `NoFindSession`.

#### Scenario: Jump opens parent
- **WHEN** find.jump is invoked on a hit `dir/file.txt` with the active pane on another path
- **THEN** the active pane path becomes `dir` and the cursor targets `file.txt` when listed

#### Scenario: Feed shows all hits in the pane
- **WHEN** feed-to-listbox runs with hits across several directories
- **THEN** the active pane lists every hit as a row, the pane chrome reports find-results mode, and a window query on the fed tab returns the hit rows

#### Scenario: Navigation exits the overlay
- **WHEN** the user navigates (enter a directory hit, parent, breadcrumb) from a fed pane
- **THEN** the tab returns to its underlying directory listing with that listing's state intact

#### Scenario: File commands act on the cursor hit
- **WHEN** a file command resolves chosen paths in a fed pane
- **THEN** it receives the cursor hit's full path, not a basename joined to the tab's directory

#### Scenario: Feed without a session is a typed error
- **WHEN** feed-to-listbox runs with no live find session
- **THEN** it fails with `NoFindSession`

### Requirement: Find reports scanned-entry progress
The find session SHALL count every entry visited by the walk and expose the count so frontends can render honest progress. The session SHALL also expose the directory currently being listed while the walk runs (none once settled). The `Query::Find` result SHALL carry `scanned` and `current_dir` alongside the window and find cursor.

#### Scenario: Scanned count reflects the walk
- **WHEN** a find over a fixture tree completes
- **THEN** the query result's `scanned` equals the number of entries the walk visited

#### Scenario: Current directory while walking
- **WHEN** a find is mid-walk
- **THEN** the query result's `current_dir` names the directory being listed, and it is absent once the walk settles
