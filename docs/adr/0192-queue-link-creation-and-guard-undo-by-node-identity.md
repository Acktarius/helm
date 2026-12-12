# 0192. Queue link creation and guard Undo by node identity

- **Status**: Accepted
- **Date**: 2026-12-12
- **Area**: VFS and file operations
- **Related**: [Link creation](../../openspec/changes/archive/2026-12-12-link-creation/proposal.md)

## Context

A symbolic link stores a path, a hard link gives a file another name, and a
Windows junction points to a directory. Removing the wrong entry can destroy
a replacement or the last name of a file. Remote servers may support link
creation without providing a stable identity for later removal.

## Decision

Queue link creation through the operation engine. Require both paths to
belong to the same provider instance and check each link kind independently.
Let the provider publish without replacing an occupant. Stage Windows
junctions beside their destination under the job's recovery tag. Offer
Undo only when the provider can identify the created node and verify the
stored target or remaining hard-link count. Remove only the verified entry.

## Alternatives considered

- **Direct frontend calls** would bypass queue conflicts, cancellation,
  recovery and the shared CLI contract.
- **Overwrite on collision** would require a separate backup and restore
  contract for displaced files.
- **Undo by path** could remove a replacement after a rename. Matching
  target text alone also fails to distinguish two successive links.
- **Provider guards** let the filesystem determine which checks it can
  enforce while keeping job policy in the engine.

## Consequences

### Positive

All frontends share the same conflict choices and retry behavior. Recovery
can discard an interrupted junction stage without traversing its target.

### Negative

SFTP link creation has no Undo. Users must inspect a destination published
just before a crash if the journal has no completed guard for it.

### Neutral

Availability varies by connection, volume and privilege. A provider can
support symbolic links while declining hard links or junctions.

## References

- [Archived design](../../openspec/changes/archive/2026-12-12-link-creation/design.md)
- [Link creation requirements](../../openspec/specs/link-creation/spec.md)
- [Undo requirements](../../openspec/specs/operation-undo/spec.md)
