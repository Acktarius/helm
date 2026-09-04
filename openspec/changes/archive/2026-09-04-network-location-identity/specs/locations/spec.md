## MODIFIED Requirements

### Requirement: Discovered SMB correlates with network Locations
Discovered `_smb._tcp` services SHALL be surfaced as OS-mount hints. When a
current network Location plausibly matches the discovered instance (best-effort
label/host correlation), the discover result MAY include that Location id.
Discovery MUST NOT mount SMB in-process and MUST NOT register a Location for an
unmounted share.

A discovered service that correlates with an existing Location describes storage
the user can already reach. Presenting it a second time as a separate candidate
offers two routes to one place and invites the reading that they are different
shares. A consumer SHALL therefore present a correlated service through its
Location rather than as an additional entry.

#### Scenario: Unmounted SMB is hint-only
- **WHEN** discover finds an SMB service and no network Location matches
- **THEN** the result describes the service as a mount hint without adding a
  Location

#### Scenario: Mounted SMB links Location id
- **WHEN** discover finds an SMB service that correlates with an existing
  network Location
- **THEN** the discover result includes that Location's id alongside the
  service metadata

#### Scenario: A correlated service is not offered twice
- **WHEN** the locations menu is composed from a Location list and a discovery
  snapshot in which one discovered SMB service carries the id of a Location
  already in that list
- **THEN** that share appears exactly once, as its Location

## ADDED Requirements

### Requirement: A network Location's label is its human name
A Location mapped from a platform drive entry SHALL carry that entry's label
unchanged. Because the platform layer now supplies a human label for GVfs SMB
shares, the Location — and therefore the pane header, the locations menu, and any
other consumer of `Location::label` — presents the human name rather than the
mount-protocol directory name.

Location **identity** SHALL remain derived from the normalized root path, not from
the label, so a label change never changes a Location's id or splits it in two.

#### Scenario: Location presents the platform's human label
- **WHEN** a Location is mapped from a drive entry whose label is a parsed share name
- **THEN** the Location's label is that human name

#### Scenario: Label does not participate in identity
- **WHEN** two Locations are derived from the same root but with different labels
- **THEN** they share the same id
