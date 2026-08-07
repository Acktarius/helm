# frontend-api — delta for phase-7-iii-deferred-chrome

## ADDED Requirements

### Requirement: Viewer state is readable over the wire API
The API SHALL expose the active viewer session through a query returning session
metadata (path, resolved mode, encoding, file size) and a mode-tagged window payload:
text lines for a requested window, hex rows for a requested window, or image info. The
query SHALL never require the file to be loaded whole; window requests are bounded by
offset and length. Querying with no open viewer session SHALL return the existing typed
no-viewer-session error.

#### Scenario: Text window round-trip
- **WHEN** `view.open` has opened a text file and the frontend queries the viewer with a window offset and length
- **THEN** the result carries the resolved mode, encoding, file size, and exactly the requested bounded window of text lines with their byte offsets

#### Scenario: Hex window round-trip
- **WHEN** the viewer session is in hex mode and a row window is queried
- **THEN** the result carries hex rows (offset, hex, ascii) for the requested window only

#### Scenario: Image info round-trip
- **WHEN** the viewer session resolved to image mode and the viewer is queried
- **THEN** the result carries format and dimensions, and a preview payload only when the file is within the preview size cap

#### Scenario: No session is a typed error
- **WHEN** the viewer query is issued with no open viewer session
- **THEN** the API returns the typed no-viewer-session error, not a generic failure

### Requirement: Quick-view state is readable over the wire API
The API SHALL expose the quick-view session through a query mirroring the viewer query
(session metadata plus mode-tagged window), addressing the quick-view session that core
keeps synced to the active cursor. Querying while quick-view is disabled SHALL return a
typed error or an explicit disabled indication, never a silent empty success.

#### Scenario: Quick-view follows the cursor
- **WHEN** quick-view is enabled and the cursor lands on a different file and the quick-view query is issued
- **THEN** the result reflects the new cursor file's content window

### Requirement: Find results are readable over the wire API
The API SHALL expose the active find session through a windowed query returning the
existing listing window contract (rows whose name carries the full path of each hit)
plus progress metadata: completeness, enumeration phase, total hits so far, and the find
cursor. Window requests are bounded by offset and length.

#### Scenario: Bounded find window with progress
- **WHEN** `find.start` is running and the frontend queries a find window
- **THEN** the result contains at most the requested number of rows and reports the enumeration phase and hit count at that moment

#### Scenario: Completed find reports completeness
- **WHEN** the walk has finished and a find window is queried
- **THEN** the result marks the session complete so a poller can stop

### Requirement: Multi-rename preview is readable over the wire API
The API SHALL expose the last computed multi-rename preview as rows (source,
destination, status: ok/unchanged/collision/invalid) together with undo availability
(whether an undo slot is armed and whether the apply job has completed).

#### Scenario: Preview rows after a preview dispatch
- **WHEN** `file.multi_rename.preview` has been executed and the preview query is issued
- **THEN** the rows returned match core's computed preview including per-row status

#### Scenario: Undo availability is honest
- **WHEN** an apply was submitted but its job has not completed
- **THEN** the preview query reports undo as not yet available

### Requirement: Saved connections are readable over the wire API
The API SHALL expose saved connections (nickname, kind, host, port, username, remote
root, auto-reconnect) together with, per connection, whether it is currently connected
and whether a credential is on file in the keychain. Secrets SHALL never appear in the
payload.

#### Scenario: Saved connections listed with status
- **WHEN** connections exist in the store and one of them is currently connected
- **THEN** the query returns all saved connections, marks the connected one, and reports keychain credential presence per connection without any secret material

### Requirement: Host-key failures are typed
The API SHALL distinguish host-key trust failures structurally: an untrusted (first-seen)
host key SHALL surface as a dedicated error kind carrying host and port, and a host-key
mismatch against known hosts SHALL surface as a distinct dedicated error kind. Neither
SHALL collapse into the generic VFS error kind.

#### Scenario: First-seen host key is a TOFU decision point
- **WHEN** a connect dispatch fails because the host key is unknown and accept-new was not set
- **THEN** the error kind identifies it as an untrusted host key with the host and port, allowing a frontend to prompt and re-dispatch with acceptance

#### Scenario: Changed host key is a refusal
- **WHEN** a connect dispatch fails because the host key differs from known hosts
- **THEN** the error kind identifies the mismatch distinctly so no frontend can render it as an acceptable prompt
