## MODIFIED Requirements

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

A tab SHALL rebind those basenames only when it opened the directory they were saved for. A tab that
fell back to the safe local root — because its saved path could not be opened, or because that path
was absent or malformed and so was never attempted — SHALL discard the saved cursor and selection
rather than resolve them against the directory it did open. The names identify entries within one
directory; resolving them against a different listing can put the cursor on an unrelated file that
happens to share a name, which a destructive command dispatched at launch would then act on.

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

#### Scenario: A tab that fell back adopts no cursor from the directory it did not open

- **WHEN** a snapshot tab's path cannot be opened, the tab falls back to the safe local root, and
  that root contains an entry whose name matches the saved cursor name
- **THEN** the restored tab has no cursor and an empty selection, rather than a cursor on the
  same-named entry there

#### Scenario: An unparseable saved path is a fallback even though its open succeeded

- **WHEN** a snapshot tab's path cannot be parsed — a non-absolute string, as a session written on
  another platform or hand-edited may hold — so the tab opens the safe local root directly and that
  open succeeds, and that root contains an entry whose name matches the saved cursor name
- **THEN** the restored tab has no cursor and an empty selection

Note that an *absent* path does not reach this case: the store substitutes its default tab path while
loading, so the tab opens that instead and never falls back. The parse guard is what this scenario
exercises.
