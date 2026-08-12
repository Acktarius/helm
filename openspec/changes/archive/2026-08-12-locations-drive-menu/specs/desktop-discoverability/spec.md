## REMOVED Requirements

### Requirement: Location strip is availability-honest
**Reason**: The always-on strip is replaced by an on-demand, pane-anchored locations menu; the availability-honesty contract moves with it.

## ADDED Requirements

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
