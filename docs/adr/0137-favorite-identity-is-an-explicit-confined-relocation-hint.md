# 0137. Favorite identity is an explicit, confined relocation hint

- **Status**: Accepted
- **Date**: 2026-11-15
- **Area**: platform identity / core navigation / interactive shells
- **Related**: [ADR-0136](0136-favorite-observations-live-in-a-machine-local-sidecar.md), ADR-0119, ADR-0120, [F7 archive](../../openspec/changes/archive/2026-11-15-favorite-durable-identity/proposal.md)

## Context

A saved path can disappear after a same-volume move. Session-scoped VFS object
identity is not a durable portable lookup key. Native guarantees differ, and an
unbounded search or a silent redirect would violate explicit navigation and
the zero-I/O browsing contract.

## Decision

Keep the saved path authoritative. Capture an optional local identity after
eligible saves and successful favorite opens. Consult it only after an explicit
missing-path open, through a platform port separate from VFS listing identity.
Record only a guaranteed volume/object key with the required reuse guard.
Unsupported configurations get a typed reason, never a weaker path/name hint.

Windows uses supported local NTFS/ReFS file-ID open. macOS requires persistent
object IDs, volume UUID and creation time. GNU Linux requires a nonzero filesystem
ID, inode and birth time and excludes weak/network/FUSE/overlay cases. Linux
search ascends at most three missing levels, descends at most three levels,
examines at most 10,000 entries and uses a 500 ms cooperative deadline.
Windows/macOS use a deadline of 2 seconds.
Do not scan other volumes/drive letters, elevate privileges or add a background
index. Logical timeout/cancellation may precede an uninterruptible native call's
return; retain the physical permit and discard its late result.

Offer only a unique freshly verified candidate on the recorded volume, outside
Trash and internal staging/undo areas. Keep the original opaque, expiring offer
and captured destination in the workspace. Confirmation must freshly resolve
the exact candidate again, check physical placement and complete identity,
inverse-map the same provider/mount, reject no-follow ancestor changes, and
recheck the durable target. Capture equality alone does not establish safe
placement. Update uses the normal revision-checked metadata edit and Undo;
Open once navigates without changing saved metadata or recording favorite health.

Run lookup and confirmation outside the Workspace lock and UI event thread.
CLI, desktop and TUI invoke the same registered command. Saved/Undo receipts
remain truthful independently of the nested listing outcome.

## Alternatives considered

- **Resolve identity before every open**: rejected because an existing replacement
  path is intentional and browsing/opening would gain avoidable work.
- **Extend VFS listing identity**: rejected because durable resolution has different
  guarantees and must not add native identity opens per listed entry.
- **Unbounded Linux scan or privileged handles**: rejected because reach would be
  unpredictable or require authority beyond normal file management.
- **Confirm from cached identity/capture alone**: rejected because a matching object
  can now be in Trash or another excluded physical placement.

## Consequences

### Positive

Renames can be repaired explicitly with ordinary Undo, preserving shared data
and captured-pane semantics. Browse counters retain the zero-work contract.

### Negative

Linux distant moves can be outside coverage. Removed volumes and changed mount
points are not searched elsewhere. Native calls can exceed cooperative deadlines.
Platform capability checks do not substitute for native execution evidence.

### Neutral

NTFS and GNU/ext4 native loops were executed; macOS native execution was explicitly
waived, not passed. ReFS/removable hardware remain unexercised. Recorded VM timings
include Windows capture-target misses and Linux elapsed overruns; proposed timing
targets do not become P1 gates. See the coverage index for actual results.

## References

- Archive: [F7 archive](../../openspec/changes/archive/2026-11-15-favorite-durable-identity/proposal.md)
- Main capabilities: [folder-identity](../../openspec/specs/folder-identity/spec.md) and [folder-navigation](../../openspec/specs/folder-navigation/spec.md).
- User support matrix: [favorite health and moved folders](../user-guide.md#favorite-health-and-moved-folders).
- Evidence: [coverage and limits](../../design/workspace-refresh/evidence/favorite-durable-identity/coverage.md).
