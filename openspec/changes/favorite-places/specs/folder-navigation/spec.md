## ADDED Requirements

### Requirement: Pair activation restores both panes with explicit sides
Pair activation SHALL use the captured invoking pane and tab, the opposite pane's active tab, and the route generations recorded at invocation. By default the left target SHALL go to the left pane and the right target to the right pane, whichever pane invoked the pair. A swap argument SHALL exchange the sides for that one activation and SHALL NOT change the stored record.

The default mode SHALL be new tabs. In that mode, each side SHALL reuse the first tab in its pane whose logical target equals that side's typed target. A reused tab SHALL be activated without being navigated, and its cursor and selection SHALL be kept. When no such tab exists, a new tab SHALL be created after validation and appended to that pane's tab strip.

A current-tabs mode SHALL instead navigate each pane's captured active tab through the shared current-tab activation.

After the activation, the invoking pane SHALL have focus. Tabs that the activation did not reuse or navigate SHALL keep their folder, cursor and selection.

#### Scenario: Default opening keeps existing work
- **WHEN** a pair is activated while both panes have selected files in their active tabs
- **THEN** each pane gains or reuses a tab at its side's target, and the previously active tabs keep their folders and selections

#### Scenario: Repeated activation does not multiply tabs
- **WHEN** the same pair is activated twice in new-tabs mode
- **THEN** the second activation reuses the tabs from the first, and no pane gains another tab

#### Scenario: Swap applies to one activation
- **WHEN** a pair is activated with swap from the right pane
- **THEN** the right target opens in the left pane and the left target in the right pane, and the stored pair still lists its original sides

#### Scenario: Current-tabs mode navigates both active tabs
- **WHEN** a pair is activated in current-tabs mode
- **THEN** each captured active tab navigates to its side's target with a history entry, and no tab is created

### Requirement: Pair failures are reported per side and never half-validated
Before either pane changes, every synchronously knowable check for both sides SHALL complete. These checks are local folder validation, target resolution, saved-connection existence, unresolved targets and stale captured tabs. Any failure SHALL leave every pane, tab, cursor, selection and history unchanged and SHALL return a typed error that names each failing side. It SHALL start no connection attempt.

A remote side SHALL be accepted into the shared connection, loading and recovery state without a synchronous network preflight. A later connection or listing failure SHALL affect only that side's tab. That tab SHALL retain the deep folder, the side's preset intent and the recovery actions, while the other side stays as opened.

The activation result SHALL report each side as opened, reused, pending connection, failed with a typed cause, or stale.

#### Scenario: Missing local side blocks both panes
- **WHEN** a pair's left folder no longer exists and its right folder is valid
- **THEN** activation fails and names the left side, neither pane changes, and no tab is created

#### Scenario: Remote side fails after acceptance
- **WHEN** a pair has a valid local left target and a remote right target whose connection fails after acceptance
- **THEN** the left side is opened, the right tab shows the shared recovery state for the saved deep folder, and retrying reaches that folder without reopening the left side

#### Scenario: Forgotten connection is a synchronous failure
- **WHEN** a pair's right side references a saved connection that has been forgotten
- **THEN** activation fails with a repair cause for the right side, and neither pane changes

### Requirement: A group opens as tabs in the invoking pane
Open group as tabs SHALL act on one group in the captured invoking pane. Eligible entries SHALL be the group's single-folder favorites, in saved order. Pairs SHALL be reported as skipped because they target both panes.

One activation SHALL open at most 16 tabs. When more than 16 entries are eligible, activation without explicit truncation acceptance SHALL fail with a typed limit error, report the eligible count and the limit, and change nothing. With acceptance, the first 16 eligible entries SHALL open, and the rest SHALL be reported as a count.

An existing tab in the invoking pane at an entry's exact typed target SHALL be reused rather than duplicated. Local entries SHALL be validated one at a time, before their tabs are created. A failing entry SHALL be skipped with its typed cause, and no empty tab SHALL be created for it. Entries with unresolved targets or forgotten connections SHALL be skipped with their repair cause.

New tabs SHALL be appended in saved order. After the activation, the tab for the first opened or reused entry SHALL be active, and the invoking pane SHALL have focus. When no entry opens or is reused, the activation SHALL fail with typed per-entry causes and change nothing. An empty group SHALL return a typed error.

Remote entries that share a saved connection SHALL use at most one connection attempt per activation.

#### Scenario: Group opens in saved order
- **WHEN** a group of three local folder favorites is opened as tabs from the left pane
- **THEN** three tabs are appended to the left pane in saved order, the first of them is active, and the right pane is unchanged

#### Scenario: Already open folder is reused
- **WHEN** the invoking pane already has a tab at the second entry's target
- **THEN** only the other two entries create tabs, and the result reports the second entry as reused

#### Scenario: Oversized group requires acceptance
- **WHEN** a group with 20 eligible entries is opened without truncation acceptance, and then again with it
- **THEN** the first request fails with the eligible count 20 and limit 16 and no tab is created, and the second opens the first 16 and reports 4 not opened

#### Scenario: Missing entry does not block the others
- **WHEN** one local entry of a group no longer exists
- **THEN** the other entries open, the missing entry is reported with its cause, and no empty tab is created for it

#### Scenario: Shared server connects once
- **WHEN** three remote entries of one disconnected saved connection are opened as tabs
- **THEN** at most one connection attempt starts for that connection, and each tab reaches its own deep folder or shared recovery state

### Requirement: Undo open reverts only untouched effects of the last place activation
The workspace SHALL keep an in-memory receipt for its most recent pair or group activation. A later such activation SHALL replace it, and the receipt SHALL end with the workspace. The receipt SHALL NOT be persisted.

Undo open SHALL revert each effect independently:
- A tab created by the activation SHALL be closed if its route has not changed since the activation and it is not the last tab in its pane.
- A tab navigated in place SHALL go back through its own history if its route generation has not changed since the activation.
- Each pane's previously active tab SHALL be reactivated if it still exists.
- Focus SHALL return to the invoking pane.

A tab changed by the user after the activation SHALL be left as it is, and the result SHALL report it. Undo open SHALL cancel any pending connection attempt owned by a tab it closes. It SHALL NOT change favorite records, files, marks in tabs it does not close, or file-operation Undo. A second Undo open, or one after the receipt is replaced, SHALL return a typed nothing-to-undo result.

#### Scenario: Undo removes a pair's new tabs
- **WHEN** a pair opened two new tabs and Undo open runs before either tab changes
- **THEN** both tabs close, and each pane's previously active tab is active again with its original folder and selection

#### Scenario: Changed tab is kept
- **WHEN** the user navigates one of the pair's new tabs into a subfolder and then runs Undo open
- **THEN** the unchanged tab closes, the navigated tab remains, and the result reports that tab as changed since the activation

#### Scenario: File undo is unaffected
- **WHEN** a file operation finished before a group was opened as tabs, and Undo open then runs
- **THEN** the group's tabs close, and the file operation's Undo remains available and unchanged

### Requirement: Pick-only resolution of a pair names one side
The shared pick-only resolution SHALL accept a pair only together with an explicit side, and SHALL return that side's typed destination without its view preset. A pair without a side SHALL return a typed side-required error that includes both sides' display forms. A group SHALL NOT resolve to a destination. Pick-only resolution SHALL keep its existing guarantee of no pane, tab, cursor, selection, history, recent-folder or connection change.

#### Scenario: Picking the right side of a pair
- **WHEN** a destination form resolves a pair with side right while its server is disconnected
- **THEN** it receives the right side's durable typed destination, and no connection, listing or workspace change occurs

#### Scenario: Unnamed side is refused
- **WHEN** a pair is resolved in pick-only mode without a side
- **THEN** a typed side-required error lists both sides' display forms

### Requirement: Folder search presents pairs and presets truthfully
Folder search SHALL match a pair by its label, alias, group and the path segments of both targets. Every query word SHALL match somewhere in the pair. Pair results SHALL be identified by record ID and SHALL NOT be merged with folder or recent results for either side. Results SHALL expose both targets with their side and each target's preset summary. Group results or group sections SHALL expose the eligible entry count for Open group as tabs. These additions SHALL keep search free of directory listing, metadata and network I/O.

#### Scenario: Search across both sides
- **WHEN** a pair has left target `~/camera/import` and right target `~/photos/2026`, and the query is `import photos`
- **THEN** the pair matches once with both targets and sides, and no provider call occurs

#### Scenario: Pair does not hide a folder favorite
- **WHEN** a single-folder favorite and a pair side share the same target
- **THEN** both appear as distinct results with their own record IDs
