## REMOVED Requirements

### Requirement: One retained scan per workspace
**Reason**: Replacing the other pane's results prevents comparisons.
**Migration**: Retain a root per pane and clear the visible tree independently.

## ADDED Requirements

### Requirement: Independent space usage scans in both panes
Helm SHALL retain at most one scan per pane and share covered results across tabs and panes until exit. A calculation inside a retained tree SHALL refresh just that subtree and propagate ancestor totals. Starting an unrelated scan SHALL preserve the tree displayed in the opposite Space usage view, transferring ownership when needed. Otherwise it SHALL replace the initiating pane's root. Navigation and focus changes MUST NOT cancel scans. The palette and CLI command `select.clear_dir_sizes` SHALL clear the visible tree, or the active pane's retained tree if outside coverage. The CLI `wait-usage` SHALL wait for both scans within one timeout.

#### Scenario: Navigating away keeps the scan running
- **WHEN** a scan is running and the tab navigates to an unrelated folder and back
- **THEN** the scan has kept making progress, and the folder shows its current progress again

#### Scenario: Rescanning inside the tree updates the ancestors
- **WHEN** a completed scan is rooted at `/r`, a file under `/r/a/b` grows by 100 bytes, and the command runs in `/r/a`
- **THEN** only `/r/a` is walked again, and the totals of `/r/a` and `/r` both grow by exactly 100 bytes

#### Scenario: Two independent trees
- **WHEN** the left pane scans /a and the right scans /b
- **THEN** both windows report their own totals and clearing or replacing the right scan leaves /a intact

#### Scenario: Leaving a shared tree
- **WHEN** both views share one scan and its original pane scans an unrelated folder
- **THEN** the opposite pane retains the shared scan and its totals

#### Scenario: Replacing a scan in the same pane
- **WHEN** the same pane starts scans of two unrelated roots in succession
- **THEN** the first scan stops and its results are discarded

#### Scenario: Clearing the last scan
- **WHEN** the last running scan is cleared
- **THEN** late completions cannot restore totals and subsequent queries have no usage decoration

## MODIFIED Requirements

### Requirement: Space usage costs nothing until a scan starts
Until the first `select.calculate_all_dir_sizes` of a workspace, and after the last scan is cleared, Helm SHALL hold no space-usage state. Under those conditions, Helm MUST NOT perform space-usage work in listing enumeration, watch handling or window queries, and no window SHALL carry a usage decoration. A running scan MUST NOT block command dispatch or window queries on its I/O. It SHALL use a fixed, small number of worker threads, independent of folder width.

#### Scenario: Idle workspaces do no usage work
- **WHEN** a workspace lists folders, applies watch events and answers window queries without ever starting a scan
- **THEN** the space-usage lookup counter stays at zero, and no window carries a usage decoration

#### Scenario: Queries stay responsive during a scan
- **WHEN** a scan is walking a provider whose listings block
- **THEN** window queries for every tab return without waiting on those listings

#### Scenario: Worker count is fixed
- **WHEN** a scan runs over a folder with 10 000 direct subfolders
- **THEN** the number of concurrent scan listings never exceeds the fixed worker count
