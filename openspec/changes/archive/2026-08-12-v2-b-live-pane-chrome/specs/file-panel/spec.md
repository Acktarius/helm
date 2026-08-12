## ADDED Requirements

### Requirement: Panel chrome renders core-owned sort and path state
Each file panel SHALL preserve its existing virtualized list/listbox semantics and render a native sort-button group labelled for that pane with Name, Size, and Modified buttons. Every button SHALL expose `aria-pressed`, an accessible label naming key and current direction, and a visible direction indicator; `aria-sort` MUST NOT be used. Breadcrumbs SHALL be labelled pane-specific `nav` landmarks built from `PaneChromeSnapshot`, with the current crumb carrying `aria-current="location"`. Header actions dispatch registered `view.sort {key}` and breadcrumb actions dispatch typed navigation through the workspace-wide `CoreCommandGateway`. Extension sort SHALL remain visibly represented on Name.

#### Scenario: Header toggles core sort with valid semantics
- **WHEN** a user activates a visible sort button
- **THEN** core toggles its sort through the gateway, row order refreshes, exactly one active button is pressed, and its name and visible indicator expose current direction without `aria-sort`

#### Scenario: Breadcrumb is typed and current location is identified
- **WHEN** a user inspects and activates a parent breadcrumb
- **THEN** the pane-labelled navigation has one current-location crumb and dispatches that parent's typed target

### Requirement: Quick filter reflects committed core state and exact window count
Each panel SHALL provide a pane-specifically labelled native search input whose draft is only an edit buffer. Live input commits through typed `SetFilter` via an atomic addressed gateway unit; successful chrome refresh supplies committed filter, while `N matches` comes solely from the exact `WindowResult` supplying displayed rows/lifecycle. Each pane SHALL have one polite match/status live region that suppresses unchanged duplicate announcements. Escape clears through core and returns focus to that pane's row scroller. No denominator, chrome total, or extra scan is allowed.

#### Scenario: Live filter updates bounded rows and count
- **WHEN** the newest filter commits
- **THEN** the panel displays its committed pattern, bounded rows, and total from one fresh `WindowResult`

#### Scenario: Duplicate status does not chatter
- **WHEN** refetch yields the same match/status message as already announced
- **THEN** the pane's sole polite live region does not announce it again

#### Scenario: Escape clears and returns row focus
- **WHEN** the labelled search input has focus and Escape is pressed
- **THEN** core commits empty filter, chrome/window refresh, and focus returns to that pane's row scroller

### Requirement: Listing lifecycle stays visible and truthful
Panel presentation SHALL derive Streaming, Slow, Failed, rows, and total from one existing bounded `WindowResult`; failure/listing error SHALL win over stale rows and use an alert, Slow SHALL differ from ordinary Streaming, and Complete SHALL select ready or empty. Nonfailure match/status uses the pane's one polite region.

#### Scenario: Failure wins over landed rows
- **WHEN** `WindowResult` reports Failed or listing error after rows land
- **THEN** the panel presents an alert rather than implying completion

#### Scenario: Slow and streaming remain distinct
- **WHEN** enumeration is Slow or incomplete Streaming
- **THEN** the panel presents the corresponding status without claiming completion
