## ADDED Requirements

### Requirement: Destination search and resolution are typed, side-effect-free observations
The API SHALL expose destination-mode folder search and destination resolution through core dispatch.

The results SHALL use plain serializable shapes carrying:
- stable favorite or result identity;
- the typed destination;
- the display form;
- the editable destination text;
- the typed availability;
- the query generation; and
- total or more information.

Errors SHALL be typed: invalid limit, oversized query, unknown ID, stale result and the store-load errors. Both observations SHALL require a live workspace and SHALL return typed `NoWorkspace` otherwise. Neither SHALL create a job, write to any store or change workspace state.

#### Scenario: Availability is data, not text
- **WHEN** a caller resolves a disconnected remote favorite as a destination
- **THEN** the result carries a typed not-connected availability with the saved connection's identity, rather than only a message string

#### Scenario: Repeated observation has no side effects
- **WHEN** destination search and resolution run repeatedly
- **THEN** the queue, the favorite store, recent folders, connections and every pane are unchanged

#### Scenario: Workspace is required
- **WHEN** destination search or resolution is queried without a workspace
- **THEN** dispatch returns typed `NoWorkspace`

### Requirement: Bounded favorite pages carry cached destination observations
Each emitted `HotlistEntry` SHALL carry an optional typed transfer destination computed by core from current in-memory favorite and mount/connection state. Core SHALL compute this data only for the emitted page, without provider, metadata, listing, store or network I/O. Existing Hotlist query shapes, bounds, saved order, groups and store-revision semantics SHALL remain unchanged; the persisted favorite record and store schema SHALL remain unchanged.

The desktop drop menu SHALL make its 50-row page usable from that single Hotlist response without per-entry bridge queries. A legacy row without destination data SHALL decode as absent and SHALL be refused with an actionable matching-core message. Actual drop SHALL still resolve the current stable favorite ID and validate the confirmed transfer afresh.

#### Scenario: One bounded page supplies current destination availability
- **WHEN** the drop menu requests 50 favorites from a collection of 1,000, including after a cached remote mount changes
- **THEN** one response contains the requested saved-order entries and their current typed destinations, no per-entry bridge calls or provider work occur, and no workspace or store state changes

### Requirement: A confirmed request submits its recorded source set
The API SHALL let a confirmed transfer request carry its recorded source set together with the confirmed destination. The source set is either a pane chosen set recorded through the existing bounded capture, or explicitly dropped items. Core SHALL submit exactly those sources through the existing operation engine. Existing conflict, error, progress and undo semantics SHALL apply, and no new operation kind or queue path SHALL be introduced.

A source set above the existing handoff bounds SHALL be refused with a typed limit error before any job exists. The bounds are 16,384 entries and 8 MiB of encoded paths. Recording a source set SHALL perform no metadata I/O.

#### Scenario: Exactly the recorded sources are transferred
- **WHEN** a request recorded three files from the left pane and is confirmed with a favorite's destination
- **THEN** one job copies exactly those three files into that destination, regardless of the left pane's selection at confirmation time

#### Scenario: Oversized source set is refused before a job exists
- **WHEN** a dropped source set exceeds the handoff entry or byte bound
- **THEN** a typed limit error is returned and no job is created

### Requirement: A dropped folder can be added as a favorite
The favorite Add action SHALL accept exactly one explicitly dropped folder location, either a Helm row or an external OS path. It SHALL confirm that the location is a folder before saving:
- For a Helm row, the check SHALL use the row's listed kind, with no I/O.
- For an external path, the check SHALL use one metadata read performed off the workspace critical path.

After the check, the ordinary favorite Add semantics SHALL apply:
- an already-saved target reveals its existing record;
- an unsaved remote first completes the shared save-connection flow;
- an unsupported route is refused with a typed reason.

More than one location, a file, or a location that no longer exists SHALL be refused with a typed reason. Such a refusal SHALL NOT change the store.

#### Scenario: A dropped external folder is saved
- **WHEN** one external folder path is added through this action
- **THEN** after one metadata read confirms it is a folder, a favorite is persisted and a fresh store load returns it

#### Scenario: A dropped file is refused
- **WHEN** the dropped location is a file or more than one location is supplied
- **THEN** a typed refusal is returned and the store revision is unchanged

### Requirement: Favorites-as-destinations contracts are headless and snapshot-guarded
A headless caller SHALL be able to drive each of these through the shared command surface:
- destination search;
- destination resolution;
- source-set recording;
- confirmed submission; and
- dropped-folder Add.

Preparing a request SHALL be observably free of jobs. The serialization snapshot and generated desktop bindings SHALL be regenerated in the same change. Every exhaustive consumer in the desktop, CLI and TUI SHALL handle the new shapes explicitly.

#### Scenario: Preparing creates nothing and confirming creates one job
- **WHEN** the CLI resolves a favorite as a destination, records a pane's chosen set, inspects the queue, and then submits the confirmed request
- **THEN** the queue was empty after preparation, and after submission exactly one job lands the recorded files' bytes in the favorite's folder

#### Scenario: The snapshot reflects the new shapes
- **WHEN** the API snapshot test runs after these shapes are added
- **THEN** the snapshot includes them and the generated desktop bindings match
