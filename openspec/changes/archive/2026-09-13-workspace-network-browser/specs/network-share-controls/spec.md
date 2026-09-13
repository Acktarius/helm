## MODIFIED Requirements

### Requirement: Explicit share browsing is bounded and recoverable
An explicit product command SHALL enumerate SMB shares using supported OS facilities and expose a bounded result through the shared API and helm-cli. The desktop SHALL offer a Server route in the invoking pane's Network-origin tab, with a server drill-in with filter, back, refresh, manual share entry, and connected/saved state. Browsing MUST be cancellable or safely abandoned with a bounded OS operation, and stale responses MUST NOT replace a newer server view. Normal discovery and cached queries MUST NOT initiate authentication or share enumeration.

#### Scenario: Enumerate and open another share
- **WHEN** the user browses Atheneum and selects Public while Storage is mounted
- **THEN** Public connects and opens in the invoking pane and Storage remains connected

#### Scenario: Enumeration fails or requires sign-in
- **WHEN** the OS cannot enumerate shares or authentication is cancelled
- **THEN** the UI reports the actionable reason, retains known shares and manual entry, and allows retry without inventing an empty successful listing

#### Scenario: Bounded results
- **WHEN** a server exposes more shares than the supported result window
- **THEN** the response is capped and explicitly indicates truncation so the user can filter or enter a known share

## ADDED Requirements

### Requirement: Share view stays compact and mount-specific
The server view SHALL show short share names with a single Status column and stable overflow actions; full canonical addresses and mount paths SHALL live in details/copy rather than repeated capacity blocks. Selecting an ambiguous endpoint SHALL require a concrete mount choice. Browse execution SHALL run outside the workspace lock and reconcile by request/server generation.

#### Scenario: Known shares survive failure
- **WHEN** authentication is cancelled during enumeration with two known shares
- **THEN** both remain marked as known/incomplete with retry and manual share entry

#### Scenario: Several instances
- **WHEN** one share has multiple mounts
- **THEN** the selected mount alone is opened or disconnected and sibling mounts remain unchanged
