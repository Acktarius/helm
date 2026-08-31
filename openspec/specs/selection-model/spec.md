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

Selection and cursor MUST be cleared when a tab navigates to a different
path, and when a listing is re-enumerated by a `Rescan`, because `EntryId`s
are only stable within one enumeration of one directory.

The reset MUST hold for **every** reader of a tab's cursor and selection, not
only for readers that take the mutable path. A reader that resolves cursor or
selection while the tab's enumeration epoch differs from its listing
session's MUST treat them as absent rather than resolving ids that belong to
the superseded enumeration. `EntryId` carries no generation tag, so a
superseded id does not fail on its own — it silently names whatever entry now
occupies that numeric slot, which is why the epoch, and not the id, is what a
reader must check (ADR-0011).

Clearing the state MAY remain lazy — performed on the next access that can
mutate the tab — provided that no reader in the meantime can resolve a
superseded id. The bounded list-window query SHALL be such a reconciling
access: before answering, it reconciles the queried tab against its session's
enumeration epoch exactly as the command path does (clearing superseded
state, rebinding the cursor onto the entry carrying its recorded basename
when one exists, and cancelling any directory-size job captured against the
superseded enumeration), so the panels' poll answers with the reconciled
cursor rather than reporting an absent cursor and selection until the next
command.

#### Scenario: Navigation clears selection

- **WHEN** a tab with a non-empty selection navigates to another directory
- **THEN** the selection is empty

#### Scenario: Rescan clears selection

- **WHEN** a watch `Rescan` re-enumerates the tab's directory
- **THEN** the selection is empty rather than referring to reassigned ids

#### Scenario: A superseded id is not resolvable between the rescan and the next cursor command

- **WHEN** a watch `Rescan` re-enumerates the tab's directory and the tab's
  cursor and selection are read before any cursor, selection or navigation
  command has run against that tab
- **THEN** they resolve to nothing, rather than to the entries now occupying
  the slots the superseded ids name

#### Scenario: A superseded cursor or selection is not persisted by basename

- **WHEN** the session is captured while the tab's enumeration epoch differs
  from its listing session's
- **THEN** the snapshot records no cursor name and no selected names, rather
  than the basenames of the entries now occupying those slots

#### Scenario: The bounded window query reconciles like a command

- **WHEN** a watch `Rescan` re-enumerates the tab's directory and the tab's
  bounded list window is queried before any command has run against that tab
- **THEN** the query reconciles the tab first and answers with the cursor
  rebound to the entry carrying its recorded basename (when that name still
  exists in the new enumeration), an empty selection, and no id resolved from
  the superseded enumeration — instead of a window with no cursor at all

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

### Requirement: A resolved entry id is recorded against the enumeration it came from

A component that resolves an `EntryId` and stores it as a tab's cursor or selection SHALL record, with it, the enumeration that id was resolved from — obtaining the id and the enumeration's epoch from a single, indivisible read of the listing.

This is the write-side counterpart of the read rule above, and it exists because the two failure directions are not symmetric. Storing a **current** id against a **superseded** epoch makes every epoch-checked reader treat it as absent, so the user is told nothing is chosen for a cursor or selection they can see. Storing a **superseded** id against a **current** epoch is worse: it leaves nothing for any reader to refuse, so the alias is blessed and acted upon.

Reading the epoch and resolving the id as two separate reads of the listing does not satisfy this: a `Rescan` may commit between them, which is reachable in ordinary use wherever a resolution runs against a listing that is still streaming.

This requirement governs **every** path that resolves an id and stores it — whether the id is found by basename (restoring a persisted session, and the find commands that land a cursor or feed hits into the selection) or taken from the active view (the pattern, invert and select-all commands, and every cursor movement). A command that stores an id it did not resolve from the listing — toggling the selection of the entry the cursor already names, for instance — performs no such read and is outside this requirement.

#### Scenario: A rescan landing while a jump waits for its listing leaves a usable cursor
- **WHEN** `find.jump` navigates to a hit's parent and a `Rescan` re-enumerates that directory while the jump is still waiting for the listing to yield the hit's name
- **THEN** the cursor the jump lands is resolvable by a file command afterwards, rather than being refused as belonging to a superseded enumeration

#### Scenario: A restored session's cursor and selection are usable
- **WHEN** a tab restored from a persisted session rebinds its cursor and selected basenames after its listing settles
- **THEN** a file command dispatched afterwards resolves them, whatever re-enumerations occurred while that listing was settling

#### Scenario: A selection made from the view survives a rescan racing the command that made it
- **WHEN** a select-all, invert or pattern-select command resolves the active view's ids and a `Rescan` commits between that command reading the tab's enumeration and resolving those ids
- **THEN** a file command dispatched afterwards acts on that selection, rather than refusing it as belonging to a superseded enumeration

#### Scenario: A cursor landed from the view survives the same race
- **WHEN** a cursor movement resolves the id at a view position and a `Rescan` commits between that command reading the tab's enumeration and resolving that id
- **THEN** a file command dispatched afterwards resolves the cursor entry, rather than refusing it

### Requirement: Pointer modifier selection resolves atomically in the active view
The selection model SHALL provide index-addressed commands for toggling one entry and selecting an inclusive cursor-to-target range. Each command MUST resolve entry ids and the listing epoch in one indivisible listing read, adopt that epoch before storing cursor or selection, and reject an out-of-range index without mutation.

A toggle-at-index SHALL preserve every other selection member and move the cursor to the target. A non-additive range SHALL replace selection membership among entries in the active view with the inclusive range while preserving selected entries hidden by a filter; an additive range SHALL add the range. When no cursor is resolvable, the range anchor SHALL be the target itself.

#### Scenario: Ctrl-click semantics toggle one row
- **WHEN** toggle-at-index targets an unselected visible row while other entries are selected
- **THEN** the target becomes selected, the other selections remain, and the cursor moves to the target

#### Scenario: Shift-click semantics replace the visible range
- **WHEN** non-additive range-to-index runs with the cursor on visible row 2 and target row 5
- **THEN** visible rows 2 through 5 are selected, visible rows outside the range are deselected, filtered-out selections remain, and the cursor moves to row 5

#### Scenario: Ctrl+Shift adds a range
- **WHEN** additive range-to-index targets a range disjoint from an existing selection
- **THEN** the inclusive range is added without clearing existing membership

#### Scenario: Range resolution survives a racing rescan
- **WHEN** a rescan commits while a modifier-selection command resolves its target
- **THEN** every stored cursor and selection id belongs to the epoch the tab records, so a subsequent file command can resolve it safely

#### Scenario: Invalid target is non-destructive
- **WHEN** either command names an index outside the active view
- **THEN** it returns a typed error and leaves cursor and selection unchanged

