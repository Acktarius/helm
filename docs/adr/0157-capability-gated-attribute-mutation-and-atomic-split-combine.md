# 0157. Capability-gated attribute mutation and atomic streaming split/combine

- **Status**: Accepted
- **Date**: 2026-12-02
- **Area**: `helm-vfs`, `helm-ops`, `helm-api`, `helm-core`, frontends
- **Related**: `openspec/changes/archive/2026-12-02-change-attributes-and-split-files/`, ADR-0012, ADR-0015, ADR-0084, ADR-0097

## Context

Helm's read-only Properties surface (ADR-0097) intentionally delegates native OS metadata inspection without performing batch edits. Users migrating from Total Commander still need cross-platform batch timestamp/attribute edits (including recursive folder trees and SFTP mounts) and fixed-size file splitting/recombining with integrity manifests. Without explicit contracts across the VFS, operation engine, and frontends, attribute edits risk silently ignoring unsupported flags, clobbering untouched metadata, or mutating symlink targets, while naive split/combine implementations risk unbounded memory usage, runaway part counts, partial/corrupted destination files on failure, or invalid undo replay.

## Decision

1. **Capability-gated tri-state `VfsProvider::set_attributes` (no symlink following).**
   Providers advertise fine-grained `Capabilities::{set_mtime, set_windows_attrs, set_posix_mode}` (projected to frontends via `Query::LocationCapabilities` and `LocationInfo.capabilities`). `VfsProvider::set_attributes` defaults to `VfsError::Unsupported` and accepts a tri-state `SetAttributesRequest` where `None` leaves the corresponding field untouched. Capability and range checks occur before any write. Symlinks are never silently followed (`FILE_FLAG_OPEN_REPARSE_POINT` on Windows, `AT_SYMLINK_NOFOLLOW` on Unix; POSIX mode on symlinks and SFTP symlink `setstat` refuse with `Unsupported`).
2. **`ChangeAttributes` as a queue job with an undo barrier.**
   `file.change_attributes` submits `JobRequest::ChangeAttributes` (`RouteSummary::Modify`), traversing real directories non-followingly when `recursive = true` with per-item progress and cancellation. Any mutating or runtime-failed attribute job installs an irreversible undo barrier (ADR-0084) so prior undo receipts never replay across altered metadata, while guaranteed pre-mutation refusals (`Unsupported`, `InvalidInput`, `NoMount`) preserve a prior `Ready` undo slot.
3. **Per-output streaming `SplitFile` and single-handle verified `CombineFiles`.**
   `file.split` (`JobRequest::SplitFile`) enforces a 64 KiB minimum part size and a 10,000-part safety cap before mutation, streams in 64 KiB chunks via a worker-local single-pass cursor, publishes each `<name>.001`.. part (widening at `.1000`) and optional TC-compatible `.crc` or `.sha256` manifest atomically as its own journaled plan item (journal format 9 lazy bump, with crash-recovery own-publication recognition and source-proof validation before cursor reuse), and records per-output undo receipts. `file.combine` (`JobRequest::CombineFiles`) auto-discovers contiguous `.001`.. parts or consumes an explicit/numerically-ordered selection into one atomic publish handle (ADR-0012), verifying companion `.crc`/`.sha256` manifests by default before publish so any corruption or error abandons the staged output with zero destination side effects.

## Alternatives considered

- **Best-effort attribute writes (silently dropping unsupported flags)** — rejected because Windows flags on Linux, POSIX modes on Windows, or writes inside archives would mislead users into believing attributes changed.
- **Single multi-output plan item for `SplitFile`** — rejected because pause, cancel, typed rename, and crash recovery could not track already-published parts or issue per-part undo receipts accurately.
- **Streaming `CombineFiles` directly into the destination file and deleting on checksum failure** — rejected because a crash or failed unlink would leave a truncated or corrupted destination observable (violating ADR-0012).
- **Chosen** — strict capability gating with tri-state patches, undo barriers for attribute changes, per-output journaled split items with bounded streaming, and single-handle pre-publish verified combine.

## Consequences

### Positive
- Every frontend (`helm-cli`, `helm-desktop`, `helm-tui`) shares one capability-driven contract and disables unsupported attribute controls honestly.
- Splitting and combining stay constant-memory (P1), crash-recoverable, conflict-safe, and undoable while preventing accidental 100k-file explosions or corrupted outputs.
- Journal format 9 activates lazily only when one of the three new job kinds is written, keeping older journals readable.

### Negative
- `ChangeAttributes` is not automatically undoable (`Ctrl+Z` reports an undo barrier) rather than attempting partial metadata restoration across recursive trees.
- `helm-ops` takes direct pure-Rust dependencies on `crc32fast` and `sha2` (already present in `Cargo.lock`).

### Neutral
- All three commands register under `Category::File` with `default_binding: None`, preserving default Total Commander keybinding snapshots while remaining reachable from the command palette and CLI.

## References

- Archive: `openspec/changes/archive/2026-12-02-change-attributes-and-split-files/`
- Specs: `openspec/specs/vfs-write/spec.md`, `openspec/specs/file-attributes-edit/spec.md`, `openspec/specs/file-split-combine/spec.md`, `openspec/specs/operation-engine/spec.md`, `openspec/specs/frontend-api/spec.md`
