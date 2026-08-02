# selection-model Specification

## Purpose
TBD - created by archiving change phase-2a-core-ui-state. Update Purpose after archive.
## Requirements
### Requirement: Selection is a set of stable entry ids
Each tab SHALL own a selection as a set of `EntryId`s. Because `EntryId`s are stable across sort and filter changes, selection MUST survive re-sorting and filtering without membership changing.

#### Scenario: Selection survives a re-sort
- **WHEN** three entries are selected and the sort key changes
- **THEN** the same three entries remain selected

#### Scenario: Selection survives filtering
- **WHEN** entries are selected and a filter is applied that hides some of them
- **THEN** the hidden entries remain in the selection set and reappear as selected when the filter is cleared

### Requirement: Selection resets when entry ids are reassigned
Selection and cursor MUST be cleared when a tab navigates to a different path, and when a listing is re-enumerated by a `Rescan`, because `EntryId`s are only stable within one enumeration of one directory.

#### Scenario: Navigation clears selection
- **WHEN** a tab with a non-empty selection navigates to another directory
- **THEN** the selection is empty

#### Scenario: Rescan clears selection
- **WHEN** a watch `Rescan` re-enumerates the tab's directory
- **THEN** the selection is empty rather than referring to reassigned ids

### Requirement: Insert toggles selection and advances the cursor
The selection command bound to `Insert` SHALL toggle the selection state of the entry under the cursor and then move the cursor to the next entry in the active view. At the last entry the cursor MUST stay in place after toggling.

#### Scenario: Insert toggles then advances
- **WHEN** `Insert` executes with the cursor on an unselected entry
- **THEN** that entry becomes selected and the cursor moves to the following view row

#### Scenario: Insert at the end does not overrun
- **WHEN** `Insert` executes with the cursor on the final view row
- **THEN** that entry toggles and the cursor remains on the final row

### Requirement: Space toggles selection and computes directory size
The selection command bound to `Space` SHALL toggle the entry under the cursor, and when that entry is a directory SHALL additionally compute its recursive size. The computation MUST run as a cancellable background job that reports completion through the event bus, and MUST NOT block command dispatch.

#### Scenario: Space on a file toggles only
- **WHEN** `Space` executes with the cursor on a file
- **THEN** the file's selection toggles and no size computation starts

#### Scenario: Directory size arrives asynchronously
- **WHEN** `Space` executes on a directory
- **THEN** the command returns immediately and the computed size is reported later through an event

#### Scenario: Size computation is cancellable
- **WHEN** a directory size computation is in progress and the tab navigates away
- **THEN** the computation is cancelled and does not report against the new listing

### Requirement: Pattern select, deselect, and invert
The selection model SHALL provide pattern-based commands: select entries matching a glob pattern, deselect entries matching a glob pattern, and invert the selection. Pattern commands MUST apply only to entries in the active view, so a filtered-out entry is unaffected.

#### Scenario: Pattern select adds matches
- **WHEN** the select-by-pattern command runs with `*.txt`
- **THEN** every `.txt` entry in the active view becomes selected and other entries are unchanged

#### Scenario: Invert flips the active view
- **WHEN** the invert command runs with two of five visible entries selected
- **THEN** the other three visible entries are selected and the original two are not

#### Scenario: Pattern commands respect the filter
- **WHEN** a filter hides a matching entry and the select-by-pattern command runs
- **THEN** the hidden entry does not become selected

### Requirement: Select all
The selection model SHALL provide a command that selects every entry in the active view.

#### Scenario: Select all covers the view
- **WHEN** the select-all command runs while a filter is active
- **THEN** exactly the entries in the filtered view are selected

### Requirement: Directory size cache on listing rows
Helm SHALL store a successfully computed recursive directory byte total from
`select.toggle_size` on that entry's listing row (`size`) for the current
enumeration so subsequent `query_window` results show the size without
recomputing. The value MUST be discarded when the listing's entry ids are
reassigned (navigation or Rescan), consistent with selection reset rules.

#### Scenario: Size is queryable after Space on a directory
- **WHEN** `select.toggle_size` runs on a directory and the background walk
  completes
- **THEN** a later `query_window` for that listing reports the computed
  recursive size on that entry's row

#### Scenario: Navigation drops the cached size
- **WHEN** a computed size is present and the tab navigates to another
  directory
- **THEN** the previous listing's size cache is not applied to the new
  enumeration

