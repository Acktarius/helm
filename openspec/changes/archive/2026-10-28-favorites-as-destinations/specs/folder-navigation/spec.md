## ADDED Requirements

### Requirement: Folder search has a destination mode
Core SHALL provide a destination mode of the shared folder search for destination fields.

Destination mode SHALL:
- search favorites only, across all groups, matching labels, aliases, group names and path segments under the shared ranking rules;
- use only exact, prefix, segment and substring matches, with no fuzzy subsequence fallback;
- return a window of at most 20 results per request, from query text of at most 1,024 UTF-8 bytes;
- cover the complete favorite collection before paging.

When the text is an explicit path or a supported remote address, destination mode SHALL return an empty result that reports path input.

Each result SHALL carry:
- the favorite's stable ID;
- its label, distinguishing path and group; and
- its destination availability.

Destination mode SHALL NOT list directories, probe metadata or start network requests. A caller SHALL be able to identify results that belong to a superseded query generation.

#### Scenario: Match beyond the first window
- **WHEN** a destination-mode query matches only favorite 999 in a collection of 1,000 favorites
- **THEN** that favorite is in the first window and no provider calls occur

#### Scenario: Scattered letters do not suggest a destination
- **WHEN** the text matches favorites only as a scattered subsequence of letters
- **THEN** destination mode returns no results

#### Scenario: Path text is not searched
- **WHEN** the text is `/srv/data`, `~/notes` or a supported remote address
- **THEN** destination mode returns no results and reports path input

#### Scenario: Oversized window is refused
- **WHEN** a caller requests more than 20 destination-mode results
- **THEN** the query returns a typed invalid-limit error without allocating the requested window

### Requirement: Folder results resolve to transfer destinations without side effects
Core SHALL extend pick-only resolution with a destination form. Resolving a favorite ID, a folder search result or an explicit path SHALL return:
- the typed destination;
- its display form;
- the exact editable destination text, ending in the platform path separator; and
- one availability: available, not connected (with the saved connection's ID and label), needs repair (with its reason), not representable as editable text, or unsupported target.

The destination text depends on the target:
- A local target's text SHALL be its exact lossless path.
- A remote favorite whose saved connection is mounted in this workspace SHALL resolve, from in-memory state only, to that connection's current mounted folder in the form a pane's path bar would accept.
- A remote favorite whose saved connection is not mounted SHALL resolve as not connected, with no destination text.

Resolution SHALL NOT:
- change any pane, tab, cursor, selection, history, recent-folder record or connection;
- start a connection, listing or metadata probe; or
- check whether the destination exists.

Checking that the destination exists belongs to the transfer request's validation.

#### Scenario: A local favorite resolves to exact editable text
- **WHEN** a local favorite for `/home/u/Archive` is resolved as a destination while both panes have selections
- **THEN** the destination text is `/home/u/Archive/`, the availability is available, and every pane, tab, selection, history and recent record is unchanged

#### Scenario: A connected remote favorite uses the current mount
- **WHEN** a remote favorite is resolved while its saved connection is mounted, including after a reconnect that changed the runtime mount identity
- **THEN** the destination text names the favorite's folder under the current mount, and no connection or listing work occurs

#### Scenario: A disconnected remote favorite is not a destination yet
- **WHEN** a remote favorite is resolved while its saved connection is not mounted
- **THEN** the result is not connected, names the saved connection, carries no destination text, and no connection attempt or sign-in prompt starts

#### Scenario: A favorite needing repair is reported
- **WHEN** a favorite whose saved connection was forgotten, or an unresolved legacy target, is resolved as a destination
- **THEN** the result reports needs repair with its reason and carries no destination text

#### Scenario: A path that cannot be edited as text is reported
- **WHEN** a local favorite's path cannot be represented losslessly as editable text
- **THEN** the result reports not representable and carries no destination text
