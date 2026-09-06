## ADDED Requirements

### Requirement: Reference pane chrome adapts at the pane boundary
The redesigned tabs, breadcrumbs, filter and footer SHALL adapt to each pane's rendered width while preserving sort, location, refresh and filter reachability. At narrow widths the filter SHALL move to its own row before the path becomes unusable. The existing accessible splitter and persisted 25–75 percent range SHALL remain supported; the document MUST NOT grow wider than the native client viewport.

#### Scenario: Narrow asymmetric split remains usable
- **WHEN** a 1024×768 window is split 25/75 or 75/25
- **THEN** both panes remain inside the viewport and each pane's path, filter, sort and refresh are reachable.

#### Scenario: Long remote path is retained
- **WHEN** the current location is a remote path wider than the pane
- **THEN** the visual path adapts without losing accessible full location or provider/connection identity.
