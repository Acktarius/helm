## ADDED Requirements

### Requirement: Pane chrome is queryable by opaque tab
Workspace SHALL produce a bounded `PaneChromeSnapshot` for any opaque tab id containing logical path, cumulative typed breadcrumb targets, API provider kind/label, committed core sort, and committed filter. It MUST NOT contain listing rows, total, or unfiltered counts; displayed total belongs to the exact `WindowResult` whose rows/lifecycle are shown.

#### Scenario: Chrome describes an arbitrary background tab without mutation
- **WHEN** a core caller queries pane chrome for a valid opaque background tab
- **THEN** it receives that tab's path, provider, sort, and filter without activating it or reading a listing total

#### Scenario: Breadcrumb targets are cumulative and typed
- **WHEN** a tab is nested below its logical root
- **THEN** each displayed crumb carries a cumulative `VPathRepr` target produced by core, including a root target

#### Scenario: Local provider identity is refined by Location
- **WHEN** a VFS Local path falls under multiple typed Location roots
- **THEN** the longest matching Location alone refines its API kind to System, Local, or Network and supplies its label

### Requirement: Quick-filter opening is a UI entry point
Workspace SHALL accept `ui.quick_filter_open` as a successful no-op that does not mutate a tab's committed filter or listing generation.

#### Scenario: Opening the editor does not clear filtering
- **WHEN** `ui.quick_filter_open` is dispatched while a filter is committed
- **THEN** dispatch succeeds and the committed filter and listing generation remain unchanged
