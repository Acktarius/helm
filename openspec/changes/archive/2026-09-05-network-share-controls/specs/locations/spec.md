## MODIFIED Requirements

### Requirement: Discovered SMB correlates with network Locations
Discovered `_smb._tcp` services SHALL be surfaced as server browse targets. When a current network Location has the same canonical SMB server identity, discovery MAY include a correlated Location id as advisory metadata. Discovery MUST NOT mount SMB in-process or register an unmounted share as a Location.

A discovered server and a mounted share are distinct objects. Consumers SHALL deduplicate the same server and the same share independently, retaining server browsing even when one or more shares are mounted. Labels and host substrings MUST NOT authorize share connection matching.

#### Scenario: Unmounted SMB is hint-only
- **WHEN** discover finds an SMB service and no share is mounted
- **THEN** the server is available for explicit browse/setup without creating a mounted Location

#### Scenario: Mounted SMB keeps server access
- **WHEN** discovery identifies Atheneum and Storage is already mounted
- **THEN** the server browse action remains available and Storage appears once as a directly openable share

#### Scenario: Multiple mounted shares
- **WHEN** Storage and Public belong to the same server
- **THEN** they retain separate share identities under one server instead of replacing each other
