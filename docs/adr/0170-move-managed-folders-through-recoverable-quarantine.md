# 0170. Move managed folders through recoverable quarantine

- **Status**: Accepted
- **Date**: 2026-12-04
- **Area**: Core, platform and safety
- **Related**: [archived change](../../openspec/changes/archive/2026-12-04-managed-folder-quarantine/proposal.md), [ADR-0168](0168-cleanup-plans-fail-closed-and-probe-git-as-untrusted.md), [managed folders plan](../managed-folders-plan.md)

## Context

A cleanup plan records a review at one point in time. A folder, its contents, or the route to it can change before Helm applies that review. The operation must leave enough evidence to find the accepted folder after an interrupted move.

## Decision

Apply accepts a current local plan and repeats the existing safety checks at the point of mutation. The plan checksum identifies accidental edits. The live checks, folder identity and configured root determine which paths can move.

Write and sync a pending receipt before moving the folder. Publish the folder within a same-volume quarantine with an atomic no-overwrite rename. Windows uses a verified source handle and holds the destination route open. Unix verifies the source in a recognizable staging location and renames through open parent descriptors. A partial batch reports its completed jobs and recovery paths.

Record the normal job in the operation queue for Undo. Keep a separate quarantine receipt to drive restore and purge. Reconcile an interrupted intent from the identity found at the original, staging or quarantine location. Mutating managed commands reconcile on entry. `managed recover` provides a direct route after a plan expires. Plan, report and purge preview remain read-only.

Purge is enabled per root by a retention value. An unset value leaves entries available for restore indefinitely. Permanently removing eligible entries needs an explicit confirmation. Sending entries to system trash is a separate action. Permanent removal reports the logical size of deleted regular files.

## Alternatives considered

- Deleting expired entries at apply time would make one stale check irreversible.
- A generic path-based move could race with a changed parent and could fall back to copying on some providers.
- Recovering while listing folders would give a read-only command unexpected disk effects.
- A separate signing key would add state to the planning workflow. Live checks already establish the authority needed for a move.

## Consequences

### Positive

An interrupted move leaves a traceable copy or a final receipt. An occupied original path stops restore, and queued moves remain undoable while their destination is intact.

### Negative

Quarantine occupies disk space until a purge. Unsupported identity or mount information blocks an affected folder. A human must inspect ambiguous interrupted states.

### Neutral

Windows and Unix use different native rename primitives while enforcing the same identity and no-overwrite rules. Existing open-file detection limitations on Unix still apply.
