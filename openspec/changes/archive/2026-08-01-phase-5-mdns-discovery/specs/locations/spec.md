## ADDED Requirements

### Requirement: Discovered SFTP feeds connect targets
Discovered `_sftp-ssh._tcp` services SHALL be exposable as connect-target
metadata (host, port, instance label) suitable for a subsequent
`locations.connect` without inventing a new Location kind. Discovery MUST NOT
perform authentication or store credentials.

#### Scenario: Discover then connect shape
- **WHEN** discover returns an SFTP service at host `nas.local` port `22`
- **THEN** the discover result includes host and port that a caller can pass to
  `locations.connect` (credentials still resolved per credentials-keychain rules)

### Requirement: Discovered SMB correlates with network Locations
Discovered `_smb._tcp` services SHALL be surfaced as OS-mount hints. When a
current network Location plausibly matches the discovered instance (best-effort
label/host correlation), the discover result MAY include that Location id.
Discovery MUST NOT mount SMB in-process and MUST NOT register a Location for an
unmounted share.

#### Scenario: Unmounted SMB is hint-only
- **WHEN** discover finds an SMB service and no network Location matches
- **THEN** the result describes the service as a mount hint without adding a
  Location

#### Scenario: Mounted SMB links Location id
- **WHEN** discover finds an SMB service that correlates with an existing
  network Location
- **THEN** the discover result includes that Location’s id alongside the
  service metadata
