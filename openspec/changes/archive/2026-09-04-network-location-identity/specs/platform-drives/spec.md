## MODIFIED Requirements

### Requirement: Multi-mount enumeration on each OS
Native drive probes SHALL enumerate more than a single trivial root where the OS provides a mount table: Linux via `/proc/mounts` with pseudo-filesystems filtered out; macOS via the platform mount list / volumes; Windows via drive letters plus mapped or UNC network roots. Pseudo or ephemeral filesystems (e.g. proc, sysfs, tmpfs on Linux) MUST NOT appear as ordinary local locations.

Ephemeral FUSE mounts that exist to serve a single application rather than to be browsed SHALL likewise be excluded — specifically the desktop document portal (`fuse.portal`) and self-mounting application bundles (`fuse.squashfuse`, `fuse.dwarfs`, and AppImage-generated `fuse.<bundle>.AppImage` filesystem types). These are not user-meaningful storage and offering them as drives is noise.

#### Scenario: Linux fixture lists a real and a network mount
- **WHEN** the Linux mounts parser is fed a fixture containing an ext4 mount and an nfs mount (and proc/sysfs lines)
- **THEN** the snapshot includes the ext4 and nfs roots, classifies nfs as network, and omits proc/sysfs

#### Scenario: Windows network root is network-kind
- **WHEN** the Windows probe includes a mapped or UNC network path
- **THEN** that entry is classified as network

#### Scenario: Portal and application-bundle mounts are omitted
- **WHEN** the Linux mounts parser is fed a fixture containing `fuse.portal`, `fuse.squashfuse`, and AppImage-generated FUSE mounts alongside a real ext4 mount
- **THEN** the snapshot includes only the ext4 root

## ADDED Requirements

### Requirement: GVfs SMB shares carry a human label
A GVfs SMB share directory is named by the mount protocol, not by a person — Cinnamon mounts `smb://host/share` as a directory literally called `smb-share:server=<host>,share=<name>`. A drive entry for such a share SHALL carry a human-readable label derived from that name's own `server=` and `share=` fields, not the raw directory name.

The label SHALL name the share first and the server second, since the share is what the user chose and the server is the qualifier. A trailing dot on an mDNS-style hostname SHALL be removed. When the name cannot be parsed, the entry SHALL fall back to the raw directory name rather than being dropped — an ugly label is better than a missing drive.

#### Scenario: Share name and server become the label
- **WHEN** a GVfs mount directory named `smb-share:server=atheneum.local.,share=storage` is enumerated
- **THEN** its drive entry's label names the share `storage` and the server `atheneum.local`, and contains neither `smb-share:` nor `server=` nor `share=`

#### Scenario: Unparseable mount name falls back rather than disappearing
- **WHEN** a directory under the GVfs root begins with `smb-share:` but carries no recognisable `share=` field
- **THEN** the entry is still enumerated, labelled with the raw directory name

#### Scenario: The mount root is unchanged
- **WHEN** a GVfs SMB share entry is produced with a parsed label
- **THEN** its `root` is still the actual mount path, so navigation and Location identity are unaffected by the label
