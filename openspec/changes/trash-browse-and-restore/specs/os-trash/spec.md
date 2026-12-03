## ADDED Requirements

### Requirement: The platform can enumerate the user's trash
`helm-platform` SHALL expose a trash inventory port next to the `Trash` port. The inventory port SHALL return the current user's trash items, each with these fields:
- an opaque, versioned item key;
- the native name;
- the original path (or unknown);
- the deletion time (or unknown);
- the size in bytes (or unknown, without a recursive walk);
- the kind;
- its source.

The port SHALL also return a status for each source: complete, partial, timed out, unreadable or not checked. It SHALL support cancellation between batches. OS-specific identity MUST stay inside `helm-platform`.

- **Windows:** the shell Recycle Bin folder for the current user. Original location, deletion date and size come from the shell's recycle properties.
- **Linux:** the freedesktop Trash specification. The sources are the home trash, plus `$topdir/.Trash/$uid` (only when that `.Trash` is a sticky, non-symlink directory) and `$topdir/.Trash-$uid` on each local or removable mount in the cached drive list. Each source has its own deadline. Network mounts SHALL be reported as not checked.
- **macOS:** the port SHALL report the inventory as unsupported, with a reason, and SHALL NOT read `~/.Trash`.

The fake SHALL serve a seeded inventory.

#### Scenario: Freedesktop item carries origin and date
- **WHEN** the Linux adapter reads a home trash whose `.trashinfo` records a percent-encoded `Path=` and a `DeletionDate=`
- **THEN** the item reports the decoded native original path and the converted deletion time

#### Scenario: Topdir trash resolves relative paths
- **WHEN** a `$topdir/.Trash-$uid` record holds a relative `Path=`
- **THEN** the original path is resolved under that topdir

#### Scenario: Insecure shared trash is ignored
- **WHEN** `$topdir/.Trash` exists without the sticky bit, or is a symlink
- **THEN** that directory is not read and the source is reported as unreadable

#### Scenario: macOS inventory is unsupported
- **WHEN** the inventory port is called on macOS
- **THEN** it returns an unsupported result with a reason and reads no trash directory

### Requirement: Trash items can be restored to a chosen local folder
The trash port SHALL restore an item, named by its inventory key and identity proof, into a supplied local destination folder without replacing anything. On Windows the restore SHALL go through the shell, with the consent behaviour of ADR-0160. On Linux it SHALL be a no-replace rename of the payload, followed by removal of its `.trashinfo` record and any `directorysizes` line for it. When that rename would cross file systems, the port SHALL return a typed `CrossVolume` error and leave the item in the trash.

#### Scenario: Restore to another folder on the same volume
- **WHEN** a FakeTrash item is restored into an empty destination folder
- **THEN** the item is present there with its original name and is gone from the inventory

#### Scenario: Linux cross-device restore refuses
- **WHEN** the rename reports a cross-device error
- **THEN** the port returns `CrossVolume`, and the payload and its `.trashinfo` are unchanged

### Requirement: Trash items can be permanently purged by identity
The trash port SHALL permanently delete only the item named by its inventory key and identity proof. When the item is missing, or its proof differs, the port SHALL refuse with `MissingOrSpent`. On Linux it SHALL remove the payload before the `.trashinfo` record. On Windows it SHALL delete through the shell without recycling. A failed purge MUST leave the item listed.

#### Scenario: Purge removes exactly one twin
- **WHEN** one of two items with the same original path is purged
- **THEN** only that item is gone and the other twin is still listed

## MODIFIED Requirements

### Requirement: Restore refuses collisions and twins
The trash port SHALL restore only the item named by its receipt or by its inventory key with an identity proof. It SHALL refuse when any of the following holds:
- the destination path is occupied;
- the receipt or item is missing, stale or already spent;
- a lookup by path only matches several trash items that cannot be distinguished.

An item addressed by its exact platform identity SHALL be restorable even when other trash items share its original path. Receipts and inventory items SHALL use one identity-checked restore implementation. Refusal MUST leave the occupying path untouched. On Windows, the restore SHALL veto any overwrite or merge in the shell progress sink and recheck the destination immediately before moving.

#### Scenario: Occupied original path blocks restore
- **WHEN** a new file exists at a receipt's original path
- **THEN** restore returns a typed collision and neither the new file nor the trash item is removed

#### Scenario: Exact identity restores one of several twins
- **WHEN** three trash items share an original path and one is restored by its inventory key while the path is free
- **THEN** that exact item is restored and the other two remain in the trash

#### Scenario: Changed item behind a key refuses
- **WHEN** an inventory key's item was restored by another application and a different item now carries the same name
- **THEN** restore returns `MissingOrSpent` and changes nothing
