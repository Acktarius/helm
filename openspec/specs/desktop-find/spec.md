# desktop-find Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: Alt+F7 opens the find panel
Executing `find.start`'s chord SHALL open a find panel containing a query form (name
pattern, optional content pattern, root prefilled from the active pane) and a results
area. Submitting the form SHALL dispatch `find.start`; reopening the panel while a find
session is live SHALL show that session's current results rather than discarding them.

#### Scenario: Panel opens with prefilled root
- **WHEN** Alt+F7 is pressed with the active pane on a directory
- **THEN** the find panel opens with the root field prefilled to that directory and focus in the name field

#### Scenario: Reopen shows the live session
- **WHEN** a find is still running, the panel was closed without cancel, and Alt+F7 is pressed again
- **THEN** the panel shows the running session's results and progress instead of a blank form

### Requirement: Results stream with honest progress
The results area SHALL render hits from bounded find-window queries in a virtualized
list, polling while the panel is open and stopping when the session reports complete.
The footer SHALL reflect the enumeration phase truthfully — in progress, failed, or
complete with hit count — and a failed root SHALL be shown as a failure, never as zero
results.

#### Scenario: Hits appear while the walk runs
- **WHEN** a find is running over a large tree
- **THEN** hits appear incrementally with a visible in-progress state, and polling stops once the session is complete

#### Scenario: Failure is not an empty result
- **WHEN** the walk fails hard on the root
- **THEN** the panel shows a failure state naming the problem instead of "0 hits"

### Requirement: Jump, feed-to-listbox, and cancel act through core commands
Enter on a highlighted hit SHALL dispatch `find.jump` for that hit, close the panel, and
focus the active pane on the jumped-to entry. The feed-to-listbox action SHALL dispatch
`find.feed_to_listbox` and close. Esc SHALL dispatch `find.cancel` when a session is
running and close the panel through the single close path. The panel SHALL register in
the overlay suppression set.

#### Scenario: Enter jumps to the hit
- **WHEN** the user highlights a hit and presses Enter
- **THEN** `find.jump` is dispatched with that hit's index, the panel closes, and a fresh query confirms the pane cursor sits on the hit

#### Scenario: Esc cancels a running find
- **WHEN** Esc is pressed while the walk is still running
- **THEN** `find.cancel` is dispatched and the panel closes

