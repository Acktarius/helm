## ADDED Requirements

### Requirement: Reference pane chrome adapts at the pane boundary
The redesigned tabs, breadcrumbs, filter and footer SHALL adapt to each pane's rendered width while preserving sort, location, refresh and filter reachability. The per-pane filter SHALL be a compact magnifier on the path strip that expands a field on its own row under that strip; it MUST NOT occupy a permanent share of the breadcrumb line. The existing accessible splitter and persisted 25–75 percent range SHALL remain supported; the document MUST NOT grow wider than the native client viewport.

#### Scenario: Narrow asymmetric split remains usable
- **WHEN** a 1024×768 window is split 25/75 or 75/25
- **THEN** both panes remain inside the viewport and each pane's path, filter, sort and refresh are reachable.

#### Scenario: Long remote path is retained
- **WHEN** the current location is a remote path wider than the pane
- **THEN** the visual path adapts without losing accessible full location or provider/connection identity.

#### Scenario: Filter stays off the breadcrumb line until opened
- **WHEN** a pane's quick filter is idle and empty
- **THEN** the path strip shows a magnifier control and the filter field does not take breadcrumb space
- **WHEN** the user activates that control or the existing quick-filter command
- **THEN** the field appears on the row under the path strip and receives focus
