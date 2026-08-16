## MODIFIED Requirements

### Requirement: Panel chrome renders core-owned sort and path state
Each file panel SHALL preserve its existing virtualized list/listbox semantics and render a native sort-button group labelled for that pane with Name, Size, and Modified buttons. Every button SHALL expose `aria-pressed`, an accessible label naming key and current direction, and a visible direction indicator; `aria-sort` MUST NOT be used. Breadcrumbs SHALL be labelled pane-specific `nav` landmarks built from `PaneChromeSnapshot`, with the current crumb carrying `aria-current="location"`. Directly below the breadcrumb row and above quick filter, each pane SHALL render a compact fixed-height capacity strip from the same live `PaneChromeSnapshot`, outside the virtualized listing rows. The desktop SHALL start one drive-cache hydration after mounting without holding its workspace lock during native probing, show a pending state until that request settles, and then trigger the existing chrome-only refresh for both panes. Header actions dispatch registered `view.sort {key}` and breadcrumb actions dispatch typed navigation through the workspace-wide `CoreCommandGateway`. Extension sort SHALL remain visibly represented on Name.

#### Scenario: Header toggles core sort with valid semantics
- **WHEN** a user activates a visible sort button
- **THEN** core toggles its sort through the gateway, row order refreshes, exactly one active button is pressed, and its name and visible indicator expose current direction without `aria-sort`

#### Scenario: Breadcrumb is typed and current location is identified
- **WHEN** a user inspects and activates a parent breadcrumb
- **THEN** the pane-labelled navigation has one current-location crumb and dispatches that parent's typed target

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
