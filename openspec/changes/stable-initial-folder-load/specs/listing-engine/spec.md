## MODIFIED Requirements

### Requirement: Explicit refresh retains its visible cached listing
A same-folder explicit refresh using the same resolved provider instance and provider-relative path SHALL keep the previously successfully completed snapshot queryable while its replacement enumeration runs. The replacement snapshot SHALL publish only after a complete successful read, in the active directories-first view. Failed or cancelled replacement reads SHALL NOT publish a partial replacement or an empty success. Read state, cancellation, errors and deadline reporting SHALL remain observable through existing listing facts. Uncached navigation and refresh through a changed provider instance SHALL retain streaming partial results. A refresh before any successful complete snapshot SHALL remain an initial read rather than treating its partial rows as a completed cache.

#### Scenario: Folders arrive late in the replacement stream
- **WHEN** refreshing a known folder while the provider delays or returns file entries before its subfolders
- **THEN** the previously visible subfolders remain queryable throughout the replacement read and the completed snapshot reflects additions and removals without duplicate rows

#### Scenario: Replacement read fails or is cancelled
- **WHEN** a replacement enumeration fails, yields an incomplete read, or is cancelled
- **THEN** cached rows remain available and no partial replacement is published as a complete successful listing

#### Scenario: Watch traffic during refresh
- **WHEN** watch events arrive while a cached replacement read is pending
- **THEN** they are consumed after that snapshot settles so the replacement cannot overwrite an already-applied newer event

#### Scenario: Refresh before the first complete snapshot
- **WHEN** a refresh interrupts an initial read that has not successfully completed
- **THEN** the new enumeration reports initial-read progress and does not advertise its predecessor's partial rows as a completed cache
