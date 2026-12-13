# 0195. Shared/exclusive local mutation lock for parallel leaf operations

- **Status**: Accepted
- **Date**: 2026-12-13
- **Area**: Local VFS / Operations throughput
- **Related**: ADR-0012, ADR-0014, ADR-0065, [performance-phase-4](../../openspec/changes/archive/2026-12-13-performance-phase-4/proposal.md)

## Context

`LocalProvider` previously acquired an exclusive process-wide mutex (`RootMutationLock`) and exclusive OS namespace lock (`Local\helm-local-namespace-v1` on Windows, `flock(LOCK_EX)` on `/` on Unix) around every single leaf mutation: `delete(Single)`, `delete(EmptyDirectory)`, `mkdir`, `fast_copy` publication, and `write` publication.

Because all 8 parallel `helm-ops` workers contended on that single exclusive lock for every file, 10,000-file small-file copy, permanent recursive delete, and parallel archive unpack were serialized one file at a time at the OS mutation boundary — causing ~2×–7× gaps against native tools (`robocopy /MT:8`, `cmd rmdir /s /q`, `tar -xf`).

The lock exists to prevent races between structural/undo-backup transitions (`stash_undo_backup`, `restore_backup`, `discard_backup`, `delete_if_proof_matches`, `relocate_if_identity_matches`, `delete(Recursive)`, `rename`) and concurrent mutations inside the same namespace. Independent leaf publications (`no_replace` / file publish), single-file unlinks, and `mkdir` on disjoint paths do not conflict with each other when no exclusive backup or structural transition is active.

## Decision

Split `RootMutationLock` and `helm_platform::namespace_lock` into **shared** (reader) and **exclusive** (writer) modes:

- **Shared lock** (`acquire_shared`): used by leaf `fast_copy` publish, `write` publish, `delete(Single)`, `delete(EmptyDirectory)`, `mkdir`, and `discard_incomplete`.
  - In-process, multiple shared holders execute concurrently under a ref-counted reader count: only the `0 → 1` transition acquires the OS shared lock, and only `1 → 0` releases it, so concurrent worker threads 2..N pay zero OS lock syscalls.
  - Cross-process, Unix uses `flock(LOCK_SH)` on `/` and Windows uses `LockFileEx` (shared mode) on a per-user lock file (`%LOCALAPPDATA%\helm\local-namespace-v1.lock`, fallback `%TEMP%`), both automatically released by the kernel on process crash or exit.
- **Exclusive lock** (`acquire_exclusive`): retained by all undo-backup transitions (`stash`, `restore`, `discard`, `delete_if_proof_matches`, `relocate_if_identity_matches`), `delete(Recursive)`, and `rename`.
  - Cross-process, Unix uses `flock(LOCK_EX)` and Windows uses `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK)`.
  - Exclusive blocks all shared holders and vice versa, firing `on_contention` identically to preserve all existing contention and crash-recovery guarantees.

## Alternatives considered

- **Per-parent directory locks:** Complex lock ordering across symlinks, mount aliases, and nested provider roots; risks deadlocks on concurrent parent/child operations.
- **Removing the namespace lock on leaf operations:** Breaks cross-provider/cross-process exclusion against concurrent `stash_undo_backup` and root-relocation tests.

## Consequences

### Positive

- All 8 worker threads execute `fast_copy` publish, `write` publish, `delete(Single)`, `delete(EmptyDirectory)`, and `mkdir` truly in parallel with zero per-file lock syscall overhead while the batch runs.
- Preserves atomic staging, undo-backup privacy, cross-process exclusion, and automatic crash cleanup.

### Negative

- On Windows, the cross-process lock uses a small 0-byte per-user lock file instead of a kernel named mutex (still auto-released by Windows on handle close / process termination).

### Neutral

- All existing `local_undo` and `local_fast_copy_errors` contention tests continue to pass unchanged because every tested pair involves at least one exclusive operation.

## References

- [performance-plan.md](../performance-plan.md)
- [Archived change](../../openspec/changes/archive/2026-12-13-performance-phase-4/proposal.md)
