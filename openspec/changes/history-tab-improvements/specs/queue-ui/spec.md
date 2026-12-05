## ADDED Requirements

### Requirement: History can be filtered from a strip above the list
The desktop History tab SHALL show a filter strip with status segments All, Problems, Completed and Cancelled, each showing its count from core, with the Problems count drawn in the danger role when non-zero; an operation-type menu (All types, Copy, Move, Delete & Trash, Rename, New folder, Attributes, Archive, Other); a path field focused by `/` that filters as the user types; and the loaded and total count of matching jobs. Filtering SHALL be performed by core through the History window query, never by hiding loaded rows. Filters SHALL persist while the app runs and reset on restart. `Escape` in the path field SHALL clear its text before it closes the drawer. When a filter matches nothing, the list SHALL say so in words that name the filter (for example "No problems in History") and offer to clear the filters.

#### Scenario: Problems filter narrows the list
- **WHEN** History holds 214 jobs, two of them with failures, and the user chooses Problems
- **THEN** the list shows exactly those two, the strip reads "2 of 2", and choosing All restores the full list at its previous scroll position

#### Scenario: Empty filter result explains itself
- **WHEN** the path filter `lisbon` matches no job
- **THEN** the list says no History entries match "lisbon" and offers Clear filters

### Requirement: History rows are grouped under day headings
History rows SHALL be grouped under sticky headings by the local calendar day of their finish time: "Today", "Yesterday", the weekday name for the rest of the last seven days, then the day and month, with the year added for other years, followed by the full date. Rows without a finish time SHALL appear last under "Time unknown". Grouping SHALL follow the loaded window order and SHALL continue across loaded pages without repeating a heading.

#### Scenario: Headings across days
- **WHEN** History holds jobs finished today, yesterday and five days ago
- **THEN** the list shows Today, Yesterday and that weekday as headings, newest first

#### Scenario: Legacy rows without a time
- **WHEN** a recovered job has no finish time
- **THEN** it appears under "Time unknown" after every dated heading

### Requirement: History rows show what happened and offer direct actions
Each desktop History row SHALL show an operation icon, a sentence title (for example "Copied 214 files"), the source and destination route, a status (failure and success counts for jobs with failures, "Completed", "Completed · N skipped" or "Cancelled at N%"), and the finish time. A row whose retry is available SHALL always show a primary **Retry N** button and, beneath the route, the first two failed items with their reasons and "+N more". Every row SHALL offer **Show source**, **Show destination** (when the operation has a destination), **Details** and **Remove from history**; these SHALL be visible on hover and on the keyboard cursor row and reachable by Tab. A row whose retry is unavailable for a reason other than having no failures SHALL show Retry disabled with the reason as its accessible description. A retry job's row SHALL say "Retry of …" naming the original operation; when the original was removed from History it SHALL say so instead of linking. Starting a retry SHALL not switch tabs; the new job appears in Active and the band.

#### Scenario: Retry from the row
- **WHEN** the user activates Retry 3 on a copy with three failed files
- **THEN** a linked copy job of those three files is submitted, the Active count increases, and the History row shows it was retried

#### Scenario: Show destination opens the other pane
- **WHEN** the left pane is active and the user activates Show destination on a copy of `C:\Pictures\Lisbon` to `E:\Backup\Pictures`
- **THEN** the right pane shows `E:\Backup\Pictures` with the cursor on `Lisbon`

#### Scenario: Old job without failure details
- **WHEN** a job recovered from an older journal had failures
- **THEN** its Retry is disabled and its accessible description says failure details weren't recorded for this job

### Requirement: History rows are fully keyboard operable
With focus on a History row, `Enter` SHALL open Details, `R` SHALL retry failed items when available, `S` SHALL show the source, `D` SHALL show the destination, `Delete` SHALL remove the row from History, `/` SHALL focus the path filter, and Up/Down SHALL move the cursor between rows, skipping headings. A hint line SHALL list these keys while the History tab has focus. These keys SHALL act only while the drawer has focus and SHALL NOT reach the panes.

#### Scenario: Keys act on the cursor row
- **WHEN** the cursor is on a failed delete row and the user presses `R`
- **THEN** that job's failed items are retried and no pane receives the key

### Requirement: History retention is editable in Settings
Settings → General SHALL show a History group with "Keep history for" (days, with "Forever" for 0) and "Keep at most" (entries), using the settings store's ranges and messages. Lowering either value SHALL first state how many entries will be removed and require confirmation before saving.

#### Scenario: Lowering asks first
- **WHEN** the user lowers "Keep at most" from 1,000 to 100 while History holds 214 entries
- **THEN** Settings states 114 entries will be removed and saves only after the user confirms
