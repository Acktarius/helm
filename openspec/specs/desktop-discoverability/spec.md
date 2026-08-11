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

