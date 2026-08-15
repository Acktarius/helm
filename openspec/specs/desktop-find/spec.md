# desktop-find Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: Alt+F7 opens the find panel
Executing `find.start`'s chord SHALL open a find panel containing a query form and a results area. The form SHALL present: name pattern, optional content pattern, root (prefilled from the active pane, with a current-pane refill affordance), Match case / Regex / Whole words options, a Files / Directories / All target selector (default All), and a collapsible Advanced section with size range (accepting `K`/`M`/`G` suffixes), modified-within presets, and max depth. Invalid input (malformed size/depth, uncompilable regex) SHALL surface inline and refuse to start. Submitting the form SHALL dispatch `find.start` with only non-default args on the wire; reopening the panel while a find session is live SHALL show that session's current results rather than discarding them.

#### Scenario: Panel opens with prefilled root
- **WHEN** Alt+F7 is pressed with the active pane on a directory
- **THEN** the find panel opens with the root field prefilled to that directory and focus in the name field

#### Scenario: Reopen shows the live session
- **WHEN** a find is still running, the panel was closed without cancel, and Alt+F7 is pressed again
- **THEN** the panel shows the running session's results and progress instead of a blank form

#### Scenario: Advanced filters reach the wire
- **WHEN** the user sets a size range, a modified preset, and a max depth and starts the search
- **THEN** `find.start` is dispatched with `size_min`/`size_max` in bytes, `modified_within_days`, and `max_depth`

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

### Requirement: Jump, feed-to-listbox, and cancel act through core commands
Enter on a highlighted hit SHALL dispatch `find.jump` for that hit, close the panel, and focus the active pane on the jumped-to entry. The feed-to-listbox action SHALL dispatch `find.feed_to_listbox` and close. While a session is running, the primary start control SHALL become a stop control dispatching `find.stop` (results remain queryable). Esc SHALL dispatch `find.cancel` when a session is running and close the panel through the single close path. The panel SHALL register in the overlay suppression set. After a feed, the active pane SHALL present the find-results mode unmistakably: a header badge naming the mode and the query (pattern, root, hit total) distinct from ordinary directory chrome.

#### Scenario: Enter jumps to the hit
- **WHEN** the user highlights a hit and presses Enter
- **THEN** `find.jump` is dispatched with that hit's index, the panel closes, and a fresh query confirms the pane cursor sits on the hit

#### Scenario: Stop keeps partial results
- **WHEN** the user stops a running find
- **THEN** `find.stop` is dispatched and the hits gathered so far remain listed and jumpable

#### Scenario: Esc cancels a running find
- **WHEN** Esc is pressed while the walk is still running
- **THEN** `find.cancel` is dispatched and the panel closes

#### Scenario: Fed pane is badged
- **WHEN** feed-to-listbox has run
- **THEN** the active pane shows a "Find results" badge with the query summary instead of looking like an ordinary folder

