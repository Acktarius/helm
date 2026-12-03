## ADDED Requirements

### Requirement: Providers optionally create links per kind
`VfsProvider` SHALL offer optional `create_link(link, kind, target)` for `LinkKind::{Symlink, Hardlink, Junction}`. The default implementation SHALL return `VfsError::Unsupported`. `Capabilities` SHALL carry one flag per kind (`create_symlink`, `create_hardlink`, `create_junction`), each defaulting to `false`. A true flag means the kind is implemented and passes the shared conformance suite. Conditions known only at call time (privilege, volume, file system) SHALL be typed errors, not capability changes. Creation SHALL fail with `AlreadyExists` and leave the occupant untouched when the link path is occupied. It SHALL never make a partly created link observable at the final name. On success it SHALL return the link's removal guard when the provider can prove link-node identity, and no guard otherwise. The mounted facade SHALL report these flags path-honestly from the serving provider, and archive providers SHALL report all three as `false`.

#### Scenario: Default provider refuses link creation
- **WHEN** `create_link` is called on a provider that does not override it
- **THEN** it returns `Unsupported` and all three link flags are false

#### Scenario: Mounted archive path reports no link kinds
- **WHEN** capabilities are queried for a path inside a mounted zip archive
- **THEN** `create_symlink`, `create_hardlink` and `create_junction` are all false

#### Scenario: Occupied link path is not replaced
- **WHEN** `create_link` targets a link path where a file already exists
- **THEN** it returns `AlreadyExists` and the existing file is byte-identical

### Requirement: Guarded link removal never follows the link
`VfsProvider` SHALL offer optional `remove_link_guarded(link, guard)`, which checks the guard and removes the link node as one provider call. It SHALL remove the node only if the path is still a link of the guarded kind with the guarded node identity. For a symbolic link or junction, the stored target SHALL also match the guard. For a hard link, the file SHALL still have at least two names. Otherwise it SHALL return a typed stale-state error and change nothing. Removal SHALL never be recursive and SHALL never follow the link, so nothing reachable through the link is read, changed or deleted. Providers without the operation SHALL return `Unsupported`.

#### Scenario: Junction removal leaves the target tree intact
- **WHEN** a guarded junction to a populated folder is removed
- **THEN** the junction is gone and every file under the target folder is unchanged

#### Scenario: Replaced link is not removed
- **WHEN** the link path now holds a real directory with the same name
- **THEN** removal returns the typed stale-state error and the directory and its contents remain

#### Scenario: Last name of a file is protected
- **WHEN** a hard link's original name was deleted, so the link is the file's only name
- **THEN** removal returns the typed stale-state error and the file remains
