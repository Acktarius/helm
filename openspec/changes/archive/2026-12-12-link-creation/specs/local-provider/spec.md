## ADDED Requirements

### Requirement: Local provider creates links with platform rules
`LocalProvider` SHALL implement `create_link` and `remove_link_guarded`. On Linux and macOS it SHALL create symbolic links with `symlink` and hard links with `link` without following the target, and SHALL report `create_junction: false`. On Windows it SHALL create symbolic links with `CreateSymbolicLinkW`, requesting unprivileged creation and setting the directory flag from the target's kind. It SHALL create hard links with `CreateHardLinkW`. It SHALL create junctions as mount-point reparse points holding the target's absolute local path, built under a journal-tagged hidden staging name and renamed into place without replacement. A failed or interrupted junction SHALL leave nothing at the final name, and its staging artefact SHALL be removable by exact tag. Platform errors SHALL map to typed errors: missing privilege for a Windows symbolic link to `PrivilegeRequired`, a hard link across volumes to `CrossDevice`, an existing link path to `AlreadyExists`, and a file system without link support to `Unsupported` naming that file system. A link guard SHALL be returned only where the provider already claims strong local identity (Linux, Windows NTFS).

#### Scenario: Windows symbolic link without privilege
- **WHEN** a symbolic link is created on Windows by a process without Developer Mode or the privilege
- **THEN** the call returns `PrivilegeRequired` and no entry exists at the link path

#### Scenario: Junction publish is all or nothing
- **WHEN** setting the junction's reparse data fails after the staging directory was created
- **THEN** no entry exists at the final link name and the tagged staging directory is removed

#### Scenario: Hard link shares the file
- **WHEN** a hard link is created on Linux or NTFS and then the file is written through its original name
- **THEN** reading the link yields the new bytes and both names report the same node identity

#### Scenario: Hard link on FAT32 is refused
- **WHEN** a hard link is requested on a FAT32 or exFAT volume
- **THEN** the call returns `Unsupported` naming the file system and nothing is created
