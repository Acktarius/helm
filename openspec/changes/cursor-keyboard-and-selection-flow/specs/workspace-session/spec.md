## ADDED Requirements

### Requirement: File tabs establish a useful cursor without an extra user key
New, restored and activated File tabs SHALL expose a cursor on an available view row, including the parent entry of an empty non-root directory. Core SHALL allow a first-row/parent landing before enumeration completes. A remembered basename SHALL be rebound when available, with a first-row fallback if absent when reading settles. Newer explicit user placement SHALL cancel automatic cursor intent. Newest-file favorite landing SHALL retain its completion-bound semantics. Initial desktop row visibility SHALL remain governed by its existing complete-reveal contract.

#### Scenario: Startup and switch need no cursor nudge
- **WHEN** a file tab starts or becomes active with available view rows
- **THEN** its next bounded observation has a usable cursor without an Arrow key

#### Scenario: Parent is available during a delayed read
- **WHEN** a non-root directory is still enumerating
- **THEN** core can place its cursor on the parent entry without waiting for completion

#### Scenario: Newer user placement wins
- **WHEN** the user places the cursor while a remembered landing is pending
- **THEN** a later batch or completion does not move it back to the remembered name

### Requirement: Successful folder creation has a guarded cursor arrival
A successful new-folder operation SHALL place the originating tab's cursor on its verified created directory once visible, provided no newer user cursor/view/navigation intent superseded it. Background completion SHALL NOT activate another tab or pane, and a replaced same-name row SHALL NOT be adopted merely by name.

#### Scenario: New folder is ready to enter
- **WHEN** a folder is successfully created and the originating view context remains current
- **THEN** its cursor lands on that folder so Enter can enter it

#### Scenario: User moves or a replacement appears
- **WHEN** newer user input supersedes creation or a different object occupies the name
- **THEN** creation completion does not steal the cursor or adopt the replacement

## MODIFIED Requirements

### Requirement: Workspace captures, debounces, and flushes session state
The workspace SHALL mark the session dirty on navigation, tab open/close, active-side change, cursor move, selection change, and history stack change. While a session store is attached, dirty state SHALL be written after a debounce of approximately 400 ms. An explicit flush (API command or workspace close) SHALL write immediately. Capture MUST record the current session-store fields from coherent workspace intent, materializing names/snapshots when writing rather than on each input. Input-path capture work SHALL remain bounded independently of a large live selection, and debounce worker count SHALL remain bounded. Deferred reads MUST preserve directory, epoch and row-replacement safety and SHALL NOT overwrite a newer explicit flush.

#### Scenario: Flush writes current state
- **WHEN** the user navigates and opens a tab, then flushes
- **THEN** `session.toml` contains the new paths and tab structure

#### Scenario: Close flushes without waiting for debounce
- **WHEN** the session is dirty and the workspace closes before the debounce fires
- **THEN** the store on disk reflects the dirty state

#### Scenario: Repeated cursor input does not materialize the full session
- **WHEN** many cursor/mark commands occur with a 135k-entry selection
- **THEN** command work does not enumerate those selected names or start an unbounded number of debounce workers, and the final write reflects coherent latest intent

#### Scenario: Replacement before a deferred write
- **WHEN** an entry slot or listing is replaced before queued intent is materialized
- **THEN** the replacement is not persisted as the user's formerly chosen entry


### Requirement: Navigation command set
The workspace SHALL implement navigation as named commands covering: enter the directory or archive under the cursor, go to parent, go to root, refresh the pane, swap the two panes, and open the directory under the cursor in the other pane.

Navigation SHALL place an initial cursor as soon as a suitable row is available, and settle named landings when the fresh listing completes: entering a directory lands it on the first row; returning to a parent directory lands it on the entry just exited. A landing queued this way MUST NOT override a cursor the user placed while the listing was still streaming, and the polled window query MUST apply a settled landing (a landing only the next command applied would show no cursor until the user touched a key).

#### Scenario: Parent navigation
- **WHEN** the parent command executes on a tab at `/a/b`
- **THEN** the tab navigates to `/a`

#### Scenario: Parent lands the cursor on the exited directory
- **WHEN** the parent command executes on a tab at `/a/b` and the `/a` listing settles
- **THEN** the cursor is on the `b` entry

#### Scenario: Enter lands the cursor on the first row
- **WHEN** the enter command navigates into a directory and its listing settles
- **THEN** the cursor is on the first row, including the parent of an empty non-root directory; only an empty root without a parent has no row

#### Scenario: Parent at root is a no-op
- **WHEN** the parent command executes on a tab already at the mount root
- **THEN** the tab remains at the root and no error is raised

#### Scenario: Swap exchanges the columns
- **WHEN** the swap command executes with left at `/a` and right at `/b`
- **THEN** left reports `/b` and right reports `/a`

### Requirement: Cursor tracks a stable entry
Each live File route SHALL track a cursor identifying at most one entry by stable `EntryId`. The cursor MUST remain on the same entry across sort and filter changes when that entry is still in the active view, and SHALL be reported as absent when the entry is filtered out with no matching content available. Workspace quick-filter changes SHALL instead land on the first matching content row when the old cursor is hidden or on the parent, preserving marks.

#### Scenario: Cursor survives a re-sort
- **WHEN** the cursor is on an entry and the sort key changes
- **THEN** the cursor is still on that same entry at its new view position

#### Scenario: Filter result becomes current
- **WHEN** a workspace quick filter hides the current entry and matching content remains
- **THEN** the first matching content row becomes current, with marks unchanged

#### Scenario: Cursor absent when filtered out
- **WHEN** a filter hides the content cursor and leaves no matching content
- **THEN** the reported content cursor index is absent

### Requirement: Workspace restores from the session store on open

When a session store is provided at workspace open, the workspace SHALL
rebuild pane columns, tab strips, active tab indices, and active side from
the loaded snapshot (or defaults when the store is missing). For an invalid or unreachable local File route, that tab SHALL use the caller-provided safe local root instead of failing the whole open. A trustworthy remote File route that cannot be opened SHALL become Unavailable with its endpoint and relative-path intent retained. Local and catalogue tabs SHALL become usable without waiting for remote connection attempts. History stacks SHALL be
seeded from the snapshot. After each tab's listing is available, the
workspace SHALL rebind cursor and selection by basename; names absent from
the listing SHALL drop those selection entries, while a missing cursor SHALL fall back to the first available row when reading settles.

A tab SHALL rebind those basenames only when it opened the directory they were saved for. A tab that
fell back to the safe local root — because its saved path could not be opened, or because that path
was absent or malformed and so was never attempted — SHALL discard the saved cursor and selection
rather than resolve them against the directory it did open. The names identify entries within one
directory; resolving them against a different listing can put the cursor on an unrelated file that
happens to share a name, which a destructive command dispatched at launch would then act on.

A saved path below the core-owned `/remote/sftp` namespace SHALL be treated as a
remote-provider path. Restore MUST open it only when a currently registered remote
Location covers that path by whole segments. If no matching remote is registered or the remote open fails, the tab SHALL become Unavailable, MUST NOT open a local directory at the same VPath, and SHALL add a bounded, secret-free issue to the restore report. The same rule SHALL apply to trustworthy SMB remote descriptors even if their old mount paths now resolve locally. A legacy SFTP path whose endpoint cannot be recovered SHALL retain unresolved remote intent and require explicit location choice; it MUST NOT guess credentials or a server.

#### Scenario: Restored tabs and active side

- **WHEN** a snapshot with left tabs `/a` and `/b` (active `/b`), right tab
  `/c`, and active side right is restored from a reachable FakeVfs fixture
- **THEN** the workspace reports those paths, active tabs, and active side

#### Scenario: Unreachable path falls back per tab

- **WHEN** a snapshot local tab path cannot be opened and a sibling tab path can
- **THEN** the bad tab opens at the safe local root and the good tab keeps
  its path

#### Scenario: Cursor and selection rebind by name

- **WHEN** a restored tab's listing contains the saved cursor and selection
  basenames
- **THEN** the cursor and selection refer to those entries after rebind

#### Scenario: A tab that fell back adopts no cursor from the directory it did not open

- **WHEN** a snapshot local tab's path cannot be opened, the tab falls back to the safe local root, and
  that root contains an entry whose name matches the saved cursor name
- **THEN** the restored tab has an empty selection and uses the fallback directory's own initial cursor rule, rather than adopting the saved same-named entry

#### Scenario: An unparseable saved path is a fallback even though its open succeeded

- **WHEN** a snapshot tab's path cannot be parsed — a non-absolute string, as a session written on
  another platform or hand-edited may hold — so the tab opens the safe local root directly and that
  open succeeds, and that root contains an entry whose name matches the saved cursor name
- **THEN** the restored tab has no cursor and an empty selection

#### Scenario: Missing SFTP mount cannot collide with local data

- **WHEN** a saved tab path is below `/remote/sftp`, no registered remote Location covers it, and the local provider contains the same path and basename
- **THEN** restore retains an Unavailable remote route with no active file cursor or selection and reports the missing provider instead of opening the local collision; basename intent is retained only for a future matching remote listing

#### Scenario: Registered SFTP mount restores the saved tab

- **WHEN** a saved tab path is below a registered remote Location root and that remote directory opens
- **THEN** restore keeps the saved path and its listing comes from the registered remote provider

Note that an *absent* path does not reach the unparseable case: the store substitutes its default tab path while
loading, so the tab opens that instead and never falls back. The parse guard is what that scenario
exercises.

#### Scenario: A slow remote does not hold local restore
- **WHEN** a stepped fixture holds a saved remote connect pending while a local tab is restored
- **THEN** the local listing and commands are usable before the fixture releases the connection and the remote tab remains pending or unavailable
