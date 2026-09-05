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

### Requirement: Panel chrome renders core-owned sort and path state
Each file panel SHALL preserve its existing virtualized list/listbox semantics and render a native sort-button group labelled for that pane with Name, Ext, Size, and Modified buttons. Every button SHALL expose `aria-pressed`, an accessible label naming key and current direction, and a visible direction indicator; `aria-sort` MUST NOT be used. Breadcrumbs SHALL be labelled pane-specific `nav` landmarks built from `PaneChromeSnapshot`, with the current crumb carrying `aria-current="location"`. The breadcrumb row SHALL end with a pane-labelled clockwise refresh button that names the existing `Ctrl+R` shortcut. Activating either pane's button SHALL address that pane's exact active tab through the workspace-wide `CoreCommandGateway`, dispatch registered `nav.refresh`, and publish only that pane's fresh bounded chrome and listing projection; it MUST NOT depend on which pane was focused before activation. Directly below the breadcrumb row and above quick filter, each pane SHALL render a compact fixed-height capacity strip from the same live `PaneChromeSnapshot`, outside the virtualized listing rows. The desktop SHALL start one drive-cache hydration after mounting without holding its workspace lock during native probing, show a pending state until that request settles, and then trigger the existing chrome-only refresh for both panes. Header actions dispatch registered `view.sort {key}` and breadcrumb actions dispatch typed navigation through the gateway. Extension sort SHALL be visibly represented on its own Ext button.

#### Scenario: Header toggles core sort with valid semantics
- **WHEN** a user activates a visible sort button
- **THEN** core toggles its sort through the gateway, row order refreshes, exactly one active button is pressed, and its name and visible indicator expose current direction without `aria-sort`

#### Scenario: Breadcrumb is typed and current location is identified
- **WHEN** a user inspects and activates a parent breadcrumb
- **THEN** the pane-labelled navigation has one current-location crumb and dispatches that parent's typed target

#### Scenario: Either pane can refresh its own view
- **WHEN** the user activates the refresh button in the inactive pane
- **THEN** the desktop activates that pane's exact current tab, dispatches `nav.refresh`, and publishes its fresh bounded view without refreshing the other pane or adding a history entry

#### Scenario: Known capacity is glanceable and accessible
- **WHEN** a pane snapshot contains a nonzero total and available byte pair
- **THEN** its strip shows a bounded used-space meter and binary-formatted used/free copy, the accessible meter label names used, free, and total values, and the value is not exposed as a live announcement

#### Scenario: Active and inactive panes preserve visual hierarchy
- **WHEN** both panes show known capacity and keyboard focus changes panes
- **THEN** only the active pane uses the existing accent fill while the inactive pane uses the existing neutral fill, with no animation or added interaction

#### Scenario: Narrow panes retain the most useful value
- **WHEN** a pane crosses the existing narrow container threshold
- **THEN** its strip keeps the meter and available-space copy while hiding the redundant visible used-space copy without changing strip height

#### Scenario: Startup capacity hydrates without blocking the workspace
- **WHEN** the desktop opens with a cold drive cache and the native probe remains blocked
- **THEN** both panes and unrelated workspace queries remain usable, and absent-capacity strips show muted `Checking space…` in their fixed-height rows

#### Scenario: Startup hydration refreshes both panes automatically
- **WHEN** the startup drive probe publishes capacity for the mounted location
- **THEN** both panes reread cache-only chrome and show known capacity without the user opening the Locations menu

#### Scenario: Unknown capacity after hydration preserves pane alignment
- **WHEN** startup hydration has settled and one pane still has no capacity object
- **THEN** that pane shows muted `Space unavailable` with no fabricated meter in the same fixed-height strip, leaving both panes' quick filters and listing headers vertically aligned

#### Scenario: Invalid and zero arithmetic remains truthful
- **WHEN** total bytes are zero or available bytes exceed total bytes
- **THEN** the strip formats the raw known values, clamps computed used bytes at zero, and renders no misleading determinate fill
