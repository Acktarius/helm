## ADDED Requirements

### Requirement: Live pane chrome is accessible and pane-responsive
Pane chrome SHALL preserve existing virtualized list/listbox semantics and use a pane-labelled native sort-button group (`aria-pressed`, key-and-direction accessible names, visible direction, no `aria-sort`), a pane-labelled breadcrumb `nav` with `aria-current="location"`, a pane-labelled search input, one duplicate-suppressing polite match/status live region per pane, failure alerts, visible focus, role-named tokens, and stable hooks. Shared header/row columns and container queries SHALL respond to pane width without row motion.

#### Scenario: Real WebKit exposes exact semantics and focus
- **WHEN** the dedicated product test inspects both panes and drives sort, breadcrumb, Ctrl+F, and Escape
- **THEN** it observes the required native elements/attributes and pane-specific labels, no `aria-sort`, one current crumb, one polite region per pane, focused search after Ctrl+F, and focused row scroller after Escape

#### Scenario: Narrow pane preserves primary actions
- **WHEN** one pane crosses a narrow container threshold
- **THEN** its own chrome adapts without viewport width while sort, breadcrumb, location, and filter remain keyboard reachable

### Requirement: Location strip is availability-honest
Desktop SHALL deduplicate Locations/connections by `location_id`, prefer a mounted Location, and choose action/copy from mounted and `connected` facts rather than availability. Mounted items open; a disconnected unmounted saved SFTP item offers connect. Unknown MUST NOT be labelled offline; deterministic connected/disconnected action state SHALL be labelled separately.

#### Scenario: Connected SFTP appears once
- **WHEN** mounted Location and connected saved connection share `location_id`
- **THEN** one mounted item renders with Available availability and open action

#### Scenario: Disconnected saved SFTP connects without false availability
- **WHEN** a disconnected saved SFTP has no mounted Location
- **THEN** it shows Unknown availability plus separate disconnected/connect action state, never Unavailable/offline

#### Scenario: Unknown network location is not offline
- **WHEN** an OS network Location reports Unknown
- **THEN** strip communicates unknown availability and retains its mounted open action
