## ADDED Requirements

### Requirement: The desktop renders the command dock row
The desktop SHALL render the dock as one row between the activity row and the
function-key bar, without adding height elsewhere. The row shows the pane folder
as the prompt (middle-truncated), the per-tab draft, and a mode chip: shell name
when the line will run, "Go to folder" for a navigate line, a warning chip while
a destructive line waits for its second Enter, and "No local shell" in non-local
panes. Drafts SHALL be kept per tab in memory, and switching tabs SHALL restore
each tab's draft. Plain typing in the file list SHALL keep driving quick search
and SHALL NOT move focus into the dock. All dock actions SHALL go through the
single command gateway.

#### Scenario: Prompt follows the active pane
- **WHEN** the active pane changes from `S:\tmp` to `C:\Users`
- **THEN** the dock prompt shows `C:\Users` and the other tab's draft is kept

#### Scenario: Typing in the list stays quick search
- **WHEN** the file list has focus with quick search set to typing and the user types `rep`
- **THEN** quick search receives `rep` and the dock draft is unchanged

### Requirement: Desktop dock keys follow TC and keep the draft safe
In the dock, Enter SHALL submit the line through `cmdline.run`. The first Enter
on a confirmation-required refusal SHALL arm the warning chip, and a second
Enter SHALL resubmit with confirmation. Any edit to the line SHALL disarm it.
While armed, the warning SHALL display the submitted line so the user can
inspect its target even when it extends past the input field.
Shift+Enter SHALL submit through `cmdline.run_in_terminal`. Up/Down and
Ctrl+E/Ctrl+X SHALL walk history, and moving past the newest entry SHALL restore
the unfinished draft. Tab SHALL accept or cycle completion for a nonempty
draft. When there are no matches, the input SHALL keep focus so editing can
continue. Tab on an empty draft SHALL move to the next control. Esc SHALL first close
an open popover, then return focus to the active pane with the draft intact.
Typing `>` into an empty dock SHALL open the Ctrl+P palette carrying the rest of
the typed text.

#### Scenario: Second Enter confirms a destructive line
- **WHEN** the user presses Enter on `rm -rf build`, sees the warning chip, and presses Enter again
- **THEN** the second submit carries confirmation and a run starts

#### Scenario: Esc keeps the draft
- **WHEN** the dock holds `git log --one` and the user presses Esc
- **THEN** focus returns to the active pane and refocusing the dock shows `git log --one`

### Requirement: The desktop shows runs in a bounded drawer
The desktop SHALL show the current run and its Stop action in the dock,
combining these controls when its expandable drawer is open above the panes. The
drawer renders the core output window with stdout and stderr distinguished, the
exit status, the run folder, a dropped-earlier marker, and Stop, Copy and
"Open in terminal" actions. A zero-exit run with no output SHALL show only a
brief success chip without opening the drawer. A failed run SHALL open the
drawer while the user is in the dock. When the user is browsing files, the
dock SHALL announce the exit and offer that run through Output without covering
the panes or moving focus. The drawer SHALL render a bounded, selectable window
of lines and refresh from run-updated events. On open it SHALL show the newest
output. Scrolling back SHALL preserve the user's reading position as output arrives.

#### Scenario: Failing command opens the drawer
- **WHEN** a run writes to stderr and exits 1 while the user is in the dock
- **THEN** the drawer opens showing the stderr lines and an exit-code-1 badge

#### Scenario: Silent success stays compact
- **WHEN** a run exits 0 with no output
- **THEN** a success chip with duration appears in the dock and the drawer stays closed

### Requirement: The desktop history popover is folder-ranked
Alt+F8, `cmdline.history_open`, or the dock's history button SHALL open an
upward popover listing core history for the active pane. Entries from this
folder are marked, and each entry shows its last exit code and age. Each row
SHALL offer Forget. Choosing a row SHALL place its line in the draft without
running it. While the popover is open, the arrow keys SHALL select a visible,
announced entry and Enter SHALL put it in the draft and close the popover.

#### Scenario: Choosing history does not run
- **WHEN** the user picks `cargo test` in the history popover
- **THEN** the dock draft becomes `cargo test` and no run starts
