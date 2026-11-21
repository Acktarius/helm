# network-browser Specification

## Purpose

Bounded network catalogue, compact Locations switching, and typed Network/Server pane routes so users can jump to known places and browse servers in a normal pane without stuffing discovery into the Locations menu.

## Requirements

### Requirement: Network catalogue joins independent facts without probing
Core SHALL project justified endpoint identities from saved records, mounted instances and discovery into a bounded catalogue. It MUST retain these independent facts, group only canonically equal endpoints, keep aliases/mount choices inspectable, and never infer availability from discovery or a display label. Queries and switcher opening MUST perform no network or capacity I/O.

#### Scenario: Saved mount appears once
- **WHEN** a saved SMB share is mounted and also advertised
- **THEN** Saved & connected contains one endpoint row with saved and mounted facts, and its server remains browsable

#### Scenario: Discovery disappears
- **WHEN** an advertisement vanishes for an endpoint with saved or mounted state
- **THEN** the known endpoint remains accessible without an Online claim

#### Scenario: Aliases are not guessed
- **WHEN** atheneum, atheneum.local and an IP have no authoritative equivalence
- **THEN** they remain distinct identities even if friendly names match

### Requirement: Catalogue windows and observations have explicit bounds
Catalogue queries SHALL default to 64 rows, cap requested rows at 256, support count-only length zero and return stable row IDs, snapshot/order generation, retained counts and truncation. Filtering SHALL apply before paging within retained data and SHALL disclose incomplete source data. Existing 128-server/256-share caches and default 15-second browse budget SHALL remain bounded.

#### Scenario: Oversize refused
- **WHEN** a caller requests 257 rows
- **THEN** a typed bound error is returned without materializing the whole source

#### Scenario: Truncated filter
- **WHEN** matching endpoints might be outside retained discovery/share data
- **THEN** the result reports incompleteness and manual address entry remains available

#### Scenario: Concurrent page update
- **WHEN** membership changes between page reads
- **THEN** generation changes allow re-anchoring rather than mixing incompatible pages

### Requirement: Discovery presentation distinguishes empty stale and failed observations
The shared workspace worker SHALL expose bounded discovery status, generation and observed timestamps for Looking, Found nearby, Previously seen, complete-empty, partial and unavailable states. Explicit refreshes SHALL coalesce; Stop search SHALL abandon the view's refresh interest without disabling other subscribers. Discovery MUST NOT authenticate, mount or enumerate shares.

#### Scenario: Partial success
- **WHEN** one discovery method fails while another returns candidates
- **THEN** successful rows remain with a short actionable partial-error notice and Details

#### Scenario: Successful empty
- **WHEN** a completed discovery round returns no candidates and no errors
- **THEN** No servers found nearby offers explicit address entry and Refresh without claiming the network is offline

#### Scenario: One subscriber stops
- **WHEN** two views share a pending refresh and one selects Stop search
- **THEN** the other still receives results and the stopping view cannot trigger cancelled navigation

### Requirement: Locations is a compact known-place switcher
Desktop SHALL keep Alt+F1/F2 targeting their corresponding panes and show This device, Saved and necessary Other connected groups with endpoint deduplication, one short state and pinned Browse network, Connect to server and Manage saved actions. It SHALL use existing platform drive classification, preserve full accessible names and omit invented zero capacity. Search SHALL disclose its retained bounds.

#### Scenario: Open a known location
- **WHEN** Enter selects a mounted row in the right switcher
- **THEN** the exact location opens only in the right target tab

#### Scenario: Switch to exploration
- **WHEN** Browse network is selected
- **THEN** the invoking pane's active tab navigates to the Network view like any other location (no tab is added, history Back returns to the previous folder) while its other tabs and the opposite pane remain unchanged

### Requirement: Network routes use one browsing composition and typed actions
Desktop SHALL render Saved & connected and Nearby using one shared two-tab control, compact Name/Type/Status rows and one overflow menu. SMB servers SHALL drill into Share/Status rows with filter, Back, Refresh and manual entry. Unsupported protocols SHALL explain external-client or OS-mount requirements and expose Copy address without unsupported Connect or automatic launch. Multiple mounts SHALL require an explicit meaningful mount choice.

#### Scenario: Server with two mounts
- **WHEN** a share has desktop-session and system mount instances
- **THEN** Open asks which instance and displays mount details without arbitrary ID-only labels

#### Scenario: Unsupported service
- **WHEN** Nearby contains NFS and WebDAV
- **THEN** their capability reasons are shown without pretending Helm can connect directly

#### Scenario: Stable keyboard focus
- **WHEN** refresh changes state or a row menu closes
- **THEN** focus returns by stable row ID and an in-progress pointer action cannot activate another endpoint

#### Scenario: Network list visual hierarchy across themes
- **WHEN** a Network or Server route is displayed in a light or dark theme
- **THEN** place names are bold, endpoint icons use the shared blue artwork, and each status label has a solid dot (green connected, gray idle or previously seen, blue found nearby, amber attention)
- **AND** endpoint rows provide room for the name and address, columns stay aligned, and the location count rests at the pane bottom when the list fits

#### Scenario: Row actions escape table clipping
- **WHEN** Actions is opened for a network endpoint or server share
- **THEN** its popup renders outside the table’s clipping area, stays within the window, and every item remains visible and clickable
- **AND** arrow keys navigate menu actions, disabled actions explain their reason, Escape returns focus to the originating row, and scrolling or clicking elsewhere dismisses the popup
