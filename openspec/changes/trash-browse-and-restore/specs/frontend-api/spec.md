## ADDED Requirements

### Requirement: Trash routes and inventory windows cross the API as bounded typed data
`helm-api` SHALL add `PaneRoute::Trash` and a trash inventory window query. The query SHALL accept pane, tab, offset, length, sort and filter. It SHALL default to 64 rows, allow at most 256, answer length 0 with a count only, and reject oversized requests with a typed error. A window SHALL carry the following:
- the inventory generation and the total count;
- the `truncated` flag and the total number seen;
- the per-source statuses;
- the platform support state and its reason;
- the rows. Each row has a key, display name, original location or null, deletion time as UTC seconds or null, size in bytes or null, kind, and source.

Native name arrays and payload paths SHALL NOT cross the API. File-window queries against a Trash route SHALL return the typed not-file-route result. Events SHALL remain invalidation-shaped.

#### Scenario: Schema snapshot covers Trash
- **WHEN** the `helm-api` schema snapshot tests run
- **THEN** the updated `PaneRoute`, trash window query and row shapes match the committed snapshot

#### Scenario: File window on Trash is refused
- **WHEN** a legacy file-window caller targets a tab showing Trash
- **THEN** it receives the typed not-file-route result

### Requirement: Trash actions and refusals are typed wire contracts
The `trash.open`, `trash.restore`, `trash.restore_to`, `trash.purge` and `trash.empty` commands SHALL take a bounded capture of pane, tab, inventory generation and selection revision, rather than arrays of item keys. `trash.restore_to` SHALL additionally carry a captured destination folder. `trash.purge` and `trash.empty` SHALL carry the `confirmed` flag.

Refusals SHALL be typed, as these variants:
- `AlreadyInTrash`
- `ConfirmationRequired` (with permanent wording)
- `StaleInventory`
- `InventoryTruncated`
- `DestinationNotLocal`
- `Unsupported` (with the platform reason)

Per-item job failures SHALL be typed, as these variants:
- `MissingOrSpent`
- `CrossVolume`
- `OriginalVolumeUnavailable`
- `Refused`

Restore-collision parking SHALL report available decisions without Overwrite. The route-union change SHALL update the schema snapshot, the generated desktop bindings, and every exhaustive desktop, CLI and TUI consumer in the same change, together with a compatibility narrative.

#### Scenario: Stale capture queues nothing
- **WHEN** `trash.restore` carries a capture whose inventory generation was replaced by a refresh
- **THEN** a typed `StaleInventory` refusal is returned and no job is queued

#### Scenario: CLI and desktop use the same contract
- **WHEN** a CLI workspace runs `exec trash.purge` with the capture from a trash window and without confirmation
- **THEN** it receives the same typed confirmation-required refusal that the desktop receives
