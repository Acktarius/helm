## ADDED Requirements

### Requirement: Workspace restores from the session store on open

When a session store is provided at workspace open, the workspace SHALL
rebuild pane columns, tab strips, active tab indices, and active side from
the loaded snapshot (or defaults when the store is missing). For each tab
path that cannot be opened, that tab SHALL use the caller-provided safe
local root instead of failing the whole open. History stacks SHALL be
seeded from the snapshot. After each tab's listing is available, the
workspace SHALL rebind cursor and selection by basename; names absent from
the listing SHALL yield an absent cursor and shall drop those selection
entries.

#### Scenario: Restored tabs and active side

- **WHEN** a snapshot with left tabs `/a` and `/b` (active `/b`), right tab
  `/c`, and active side right is restored from a reachable FakeVfs fixture
- **THEN** the workspace reports those paths, active tabs, and active side

#### Scenario: Unreachable path falls back per tab

- **WHEN** a snapshot tab path cannot be opened and a sibling tab path can
- **THEN** the bad tab opens at the safe local root and the good tab keeps
  its path

#### Scenario: Cursor and selection rebind by name

- **WHEN** a restored tab's listing contains the saved cursor and selection
  basenames
- **THEN** the cursor and selection refer to those entries after rebind

### Requirement: Workspace captures, debounces, and flushes session state

The workspace SHALL mark the session dirty on navigation, tab open/close,
active-side change, cursor move, selection change, and history stack
change. While a session store is attached, dirty state SHALL be written
after a debounce of approximately 400 ms. An explicit flush (API command or
workspace close) SHALL write immediately. Capture MUST record the v1
session-store fields from live workspace state.

#### Scenario: Flush writes current state

- **WHEN** the user navigates and opens a tab, then flushes
- **THEN** `session.toml` contains the new paths and tab structure

#### Scenario: Close flushes without waiting for debounce

- **WHEN** the session is dirty and the workspace closes before the debounce
  fires
- **THEN** the store on disk reflects the dirty state
