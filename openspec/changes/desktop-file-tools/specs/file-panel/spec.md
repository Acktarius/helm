## ADDED Requirements

### Requirement: Deferred bounded file-type icons
File rows SHALL show an immediate generic icon and enrich it with bundled file-type artwork from a deferred catalog. Resolution SHALL use only names/kinds already present in bounded listing windows, coalesce duplicate types, bound cache and scheduled work, and ignore stale deliveries after navigation or disposal. Icons MUST NOT add file metadata/content reads, per-entry native probes, whole-directory frontend state, blocking listing dependencies, or row-height changes.

#### Scenario: Icons are slow or unavailable
- **WHEN** the icon catalog is delayed or fails to load
- **THEN** navigation, filtering and scrolling continue with generic icons and no unbounded retries

#### Scenario: Many files share one type
- **WHEN** a large directory contains repeated file extensions
- **THEN** resolution work is limited by the visible window's distinct types and the bounded cache, not directory size

### Requirement: Extension column reuses loaded names and existing sort
Panes SHALL show Name, Ext, Size, and Modified columns with aligned headers and cells. For files the extension SHALL be the suffix after the last non-leading dot, and Name SHALL display the remaining base; directories and dotfiles without another dot SHALL retain their full name and an empty extension. Full filenames SHALL remain accessible and authoritative for paths, filters, selection, and activation. Ext sorting SHALL use existing core `SortKey::Ext`, with no extra I/O, listing fields, or full-list frontend processing.

#### Scenario: Compound and hidden names
- **WHEN** the pane contains `archive.tar.gz`, `.bashrc`, `.config.json`, and a directory named `folder.d`
- **THEN** the cells follow the last non-leading dot rule for files while retaining complete directory names and exact accessible filenames

#### Scenario: Extension sort is addressed
- **WHEN** an Ext header is activated
- **THEN** the existing addressed sort gateway sorts that pane through core, preserving current stale-window guards

## MODIFIED Requirements

### Requirement: Rows drag the chosen set to the opposite pane
The desktop file panel SHALL expose each rendered file or directory row as an in-app drag source and the opposite pane as a valid drop target. A valid internal drop SHALL target the destination pane's current active directory. It MUST NOT treat a hovered child directory as a nested destination or submit internal transfer work for a same-pane drop. External OS file imports and native exports SHALL follow the `file-interchange` capability.

The internal drag SHALL use the existing chosen-set rule: a non-empty core selection takes precedence; otherwise the dragged row is used after its current view index is resolved by core. Default and Ctrl-modified internal drops SHALL copy, Shift-modified drops SHALL move, and Ctrl SHALL win when both modifiers are held.

#### Scenario: Unselected state copies the dragged row
- **WHEN** the selection is empty and a rendered row is dragged to the opposite pane without Shift
- **THEN** the row is resolved through core and `file.copy` targets the destination pane's current directory

#### Scenario: Existing selection remains the chosen set
- **WHEN** one or more entries are selected and any rendered row is dragged to the opposite pane
- **THEN** the existing selected set is submitted through the same selection-or-cursor rule used by F5/F6

#### Scenario: Shift changes the operation to move
- **WHEN** a valid cross-pane drop ends with Shift held and Ctrl not held
- **THEN** `file.move` is submitted instead of `file.copy`

#### Scenario: Invalid sources and targets do no work
- **WHEN** an internal drag is malformed or dropped in its source pane, or an external drag fails file-interchange validation
- **THEN** no file-operation job is submitted
