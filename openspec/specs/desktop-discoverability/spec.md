# desktop-discoverability Specification

## Purpose
TBD - created by archiving change v2-b-mouse-pane-interactions. Update Purpose after archive.
## Requirements
### Requirement: The dual-pane splitter is visible, bounded, and accessible
The desktop SHALL render a visible separator between the two file panes. A pointer drag SHALL resize the panes continuously, and the focused separator SHALL support keyboard resizing. The split SHALL remain within 25–75 percent so neither pane can be collapsed or made unusable.

The separator SHALL expose native accessibility semantics including vertical orientation and its current, minimum, and maximum values. Rows SHALL retain the no-row-motion rule; only pane geometry changes during a drag.

#### Scenario: Pointer drag resizes both panes
- **WHEN** the user drags the separator toward the right
- **THEN** the left pane grows, the right pane shrinks, and neither crosses the configured bound

#### Scenario: Keyboard resizes and resets
- **WHEN** the focused separator receives Left, Right, Home, End, or Enter
- **THEN** it adjusts toward the corresponding bound or resets to 50 percent and reports the new accessible value

#### Scenario: Resize never collapses a pane
- **WHEN** pointer movement continues beyond either side of the window
- **THEN** the split clamps at 25 or 75 percent rather than hiding a pane

### Requirement: The split persists without blocking interaction
The desktop SHALL load the split from typed settings before rendering the pane grid and SHALL persist one final value when a pointer or keyboard resize completes. A failed settings write SHALL leave the current process usable and surface the failure; it MUST NOT report persistence success.

#### Scenario: Restart restores the split
- **WHEN** the user completes a resize and restarts Helm with the same settings store
- **THEN** the pane grid restores the persisted percentage

#### Scenario: Persistence failure stays visible
- **WHEN** the settings store rejects a completed resize
- **THEN** the live panes remain usable and the shell shows the actionable settings error

### Requirement: Live pane chrome is accessible and pane-responsive
Pane chrome SHALL preserve existing virtualized list/listbox semantics and use a pane-labelled native sort-button group (`aria-pressed`, key-and-direction accessible names, visible direction, no `aria-sort`), a pane-labelled breadcrumb `nav` with `aria-current="location"`, a pane-labelled search input, one duplicate-suppressing polite match/status live region per pane, failure alerts, visible focus, role-named tokens, and stable hooks. Shared header/row columns and container queries SHALL respond to pane width without row motion.

#### Scenario: Real WebKit exposes exact semantics and focus
- **WHEN** the dedicated product test inspects both panes and drives sort, breadcrumb, Ctrl+F, and Escape
- **THEN** it observes the required native elements/attributes and pane-specific labels, no `aria-sort`, one current crumb, one polite region per pane, focused search after Ctrl+F, and focused row scroller after Escape

#### Scenario: Narrow pane preserves primary actions
- **WHEN** one pane crosses a narrow container threshold
- **THEN** its own chrome adapts without viewport width while sort, breadcrumb, location, and filter remain keyboard reachable

### Requirement: Location menu is availability-honest
Desktop SHALL offer locations through an on-demand, pane-anchored menu opened by a visible per-pane drive-menu button or the `panel.drive_menu` chord, not through an always-on strip. The menu SHALL deduplicate Locations/connections by `location_id`, prefer a mounted Location, and choose action/copy from mounted and `connected` facts rather than availability. Mounted items open; a disconnected unmounted saved SFTP item offers connect. Unknown MUST NOT be labelled offline; deterministic connected/disconnected action state SHALL be labelled separately.

#### Scenario: Drive-menu button opens the menu for its pane
- **WHEN** the user activates a pane's drive-menu button (or Alt+F1/F2 targets the pane)
- **THEN** the locations menu opens anchored to that pane and confirms navigate that pane's active tab

#### Scenario: Connected SFTP appears once
- **WHEN** mounted Location and connected saved connection share `location_id`
- **THEN** one mounted item renders with Available availability and open action

#### Scenario: Disconnected saved SFTP connects without false availability
- **WHEN** a disconnected saved SFTP has no mounted Location
- **THEN** it shows Unknown availability plus separate disconnected/connect action state, never Unavailable/offline

#### Scenario: Unknown network location is not offline
- **WHEN** an OS network Location reports Unknown
- **THEN** the menu communicates unknown availability and retains its mounted open action

