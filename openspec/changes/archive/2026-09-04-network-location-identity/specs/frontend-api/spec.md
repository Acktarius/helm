## ADDED Requirements

### Requirement: Breadcrumbs are rooted at the covering Location
`PaneChromeSnapshot.breadcrumbs` SHALL use the longest-prefix cached `Location`
covering the tab's logical path as the effective winner. When that winner is a Network
or Remote `Location`, the trail SHALL begin with its label rather than the filesystem
root. When the winner is a System or Local `Location`, the trail SHALL begin at the
filesystem root even if a shallower Network or Remote `Location` also covers the path.

This exists because an OS-mounted network share sits deep under machine-generated
plumbing: a GVfs SMB share lives at `/run/user/<uid>/gvfs/<mount-name>`, so a
root-anchored trail spends four crumbs on `run`, `user`, the numeric uid, and
`gvfs` before reaching anything the user recognises, and then truncates. None of
those segments is a place the user chose or would navigate to deliberately.

Each crumb's navigation target SHALL remain the full cumulative logical path, so
rooting changes only what is displayed, never where a crumb goes. When no Location
covers the path, breadcrumbs SHALL begin at the filesystem root exactly as before.
Location matching SHALL read only the already-cached registry and MUST NOT probe
the filesystem. System and Local winners SHALL retain the filesystem-rooted trail.

#### Scenario: A share's trail starts at the share
- **WHEN** a tab's path lies under a cached network Location whose root is the mount point
- **THEN** the first crumb is that Location's label and no crumb names a path segment above the Location root

#### Scenario: Crumb targets are unchanged by rooting
- **WHEN** a Location-rooted breadcrumb trail is produced
- **THEN** each crumb's target is the same full cumulative logical path it would have carried in a root-anchored trail

#### Scenario: A local path keeps the filesystem root
- **WHEN** a tab's path is covered by no Location or only by a System or Local Location
- **THEN** the trail begins at the filesystem root, unchanged from previous behaviour

#### Scenario: A deeper local Location wins over an outer network Location
- **WHEN** a path is covered by an outer Network or Remote Location and a deeper System or Local Location
- **THEN** the deeper Location is the effective winner and the trail begins at the filesystem root

#### Scenario: Deepest Location wins
- **WHEN** a path is covered by two cached Network or Remote Locations, one nested inside the other
- **THEN** the trail is rooted at the deeper one
