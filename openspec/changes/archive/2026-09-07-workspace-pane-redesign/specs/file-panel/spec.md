## ADDED Requirements

### Requirement: File panes match the approved workspace references
Both panes SHALL match the measured tabs, path/filter, headers, rows and footer of the Daylight/Night images using shared tokens and bounded core snapshots. Name text SHALL lead metadata; file-type color SHALL concentrate in existing themed icons. Active/inactive, selected/unselected, cursor/selected-cursor, hover and keyboard-focus states SHALL remain distinguishable, with blue selection and brass active cursor.

#### Scenario: Cursor is independent of selected files
- **WHEN** two rows are selected and the cursor moves to another row
- **THEN** only selected rows keep selection fill while the cursor row has its distinct outline; selection is unchanged.

#### Scenario: Inactive pane keeps state
- **WHEN** focus switches to the opposite pane
- **THEN** the former pane retains readable selection and cursor state with distinct inactive styling.

#### Scenario: Presentation changes stay bounded
- **WHEN** themes, density or icon size change on a large directory
- **THEN** no full-directory frontend state, new enumeration, per-file metadata probe or row animation is introduced.

## MODIFIED Requirements

### Requirement: Panel chrome renders core-owned sort and path state
Each file panel SHALL preserve its existing virtualized list/listbox semantics and render a native sort-button group labelled for that pane with Name, Ext, Size, and Modified buttons. Every button SHALL expose `aria-pressed`, an accessible label naming key and current direction, and a visible direction indicator; `aria-sort` MUST NOT be used. Breadcrumbs SHALL be labelled pane-specific `nav` landmarks built from `PaneChromeSnapshot`, with the current crumb carrying `aria-current="location"`. Pane chrome SHALL expose a compact pane-labelled clockwise refresh action, directly or through its pane menu, that names the existing `Ctrl+R` shortcut. Activating either pane's button SHALL address that pane's exact active tab through the workspace-wide `CoreCommandGateway`, dispatch registered `nav.refresh`, and publish only that pane's fresh bounded chrome and listing projection; it MUST NOT depend on which pane was focused before activation. In its footer below the listing, each pane SHALL render one compact fixed-height capacity readout from the same live `PaneChromeSnapshot`, outside the virtualized listing rows. The desktop SHALL start one drive-cache hydration after mounting without holding its workspace lock during native probing, show a pending state until that request settles, and then trigger the existing chrome-only refresh for both panes. Header actions dispatch registered `view.sort {key}` and breadcrumb actions dispatch typed navigation through the gateway. Extension sort SHALL be visibly represented on its own Ext button.

#### Scenario: Header toggles core sort with valid semantics
- **WHEN** a user activates a visible sort button
- **THEN** core toggles its sort through the gateway, row order refreshes, exactly one active button is pressed, and its name and visible indicator expose current direction without `aria-sort`

#### Scenario: Breadcrumb is typed and current location is identified
- **WHEN** a user inspects and activates a parent breadcrumb
- **THEN** the pane-labelled navigation has one current-location crumb and dispatches that parent's typed target

#### Scenario: Network location identity lives on the first crumb
- **WHEN** a pane is showing a named non-local location
- **THEN** the first breadcrumb carries that location's provider glyph and nickname as one trail, with no separate provider chip beside the path

#### Scenario: Either pane can refresh its own view
- **WHEN** the user activates the refresh button in the inactive pane
- **THEN** the desktop activates that pane's exact current tab, dispatches `nav.refresh`, and publishes its fresh bounded view without refreshing the other pane or adding a history entry

#### Scenario: Known capacity is glanceable and accessible
- **WHEN** a pane snapshot contains a nonzero total and available byte pair
- **THEN** its footer shows a bounded used-space meter and binary-formatted available/total copy once, the accessible meter label names used, free, and total values, and the value is not exposed as a live announcement

#### Scenario: Active and inactive panes preserve visual hierarchy
- **WHEN** both panes show known capacity and keyboard focus changes panes
- **THEN** both capacity meters retain the approved blue role while the active pane is distinguished by its separate brass focus indicator, with no animation or added interaction

#### Scenario: Narrow panes retain the most useful value
- **WHEN** a pane crosses the existing narrow container threshold
- **THEN** its footer keeps available-space copy, hides optional total copy before clipping, and retains the meter where it fits without changing footer height

#### Scenario: Startup capacity hydrates without blocking the workspace
- **WHEN** the desktop opens with a cold drive cache and the native probe remains blocked
- **THEN** both panes and unrelated workspace queries remain usable, and absent-capacity footers show muted `Checking space…` in their fixed-height rows

#### Scenario: Startup hydration refreshes both panes automatically
- **WHEN** the startup drive probe publishes capacity for the mounted location
- **THEN** both panes reread cache-only chrome and show known capacity without the user opening the Locations menu

#### Scenario: Unknown capacity after hydration preserves pane alignment
- **WHEN** startup hydration has settled and one pane still has no capacity object
- **THEN** that pane shows muted `Space unavailable` with no fabricated meter in the same fixed-height footer, leaving both panes' quick filters and listing headers vertically aligned

#### Scenario: Invalid and zero arithmetic remains truthful
- **WHEN** total bytes are zero or available bytes exceed total bytes
- **THEN** the footer formats the raw known values, clamps computed used bytes at zero, and renders no misleading determinate fill

### Requirement: Extension column reuses loaded names and existing sort
Panes SHALL show Name, Ext, Size, and Modified columns with aligned headers and cells. For files the extension SHALL be the suffix after the last non-leading dot, and Name SHALL display the full filename, including that suffix, as in the approved workspace images; directories and dotfiles without another dot SHALL retain their full name and an empty extension. Full filenames SHALL remain accessible and authoritative for paths, filters, selection, and activation. Ext sorting SHALL use existing core `SortKey::Ext`, with no extra I/O, listing fields, or full-list frontend processing.

#### Scenario: Compound and hidden names
- **WHEN** the pane contains `archive.tar.gz`, `.bashrc`, `.config.json`, and a directory named `folder.d`
- **THEN** the cells follow the last non-leading dot rule for files while retaining complete directory names and exact accessible filenames

#### Scenario: Extension sort is addressed
- **WHEN** an Ext header is activated
- **THEN** the existing addressed sort gateway sorts that pane through core, preserving current stale-window guards
