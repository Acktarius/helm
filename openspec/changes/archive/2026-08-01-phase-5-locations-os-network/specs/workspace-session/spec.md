## ADDED Requirements

### Requirement: Opening a location updates the pane path
When `locations.open` succeeds, the workspace SHALL set the target pane’s active tab path to the Location’s root and refresh listing through the normal navigation path.

#### Scenario: After open, window query shows the new path
- **WHEN** a location is opened into the left pane
- **THEN** a subsequent window/path query for that pane reports the Location root
