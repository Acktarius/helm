# 0150. Windows local Undo uses NTFS file identity

- **Status**: Accepted
- **Date**: 2026-11-20
- **Area**: helm-vfs / helm-platform / helm-ops
- **Related**: docs/ux-remediation-plan-2026-11-20.md (UX-03), openspec/specs/operation-undo, ADR-0084, ADR-0139

## Context

The local provider armed Undo only on Linux. Its proofs hash content (or a
directory's direct child names) together with a `stat` fingerprint — device,
inode, mode, size, mtime and ctime — and strong paths were bound to an accepted
root descriptor. Windows reported every local mutation irreversible, so Copy,
Move, Rename, New folder, New file and Multi-rename could never be undone, and
the tooltip showed raw text such as `provider published /C/... without a strong
mutation proof`. ADR-0084 forbids arming Undo from size or time alone.

## Decision

- **Identity comes from an open handle.** Every Windows observation opens the
  node with attribute-only access, full sharing and no link following, and
  reads `FILE_ID_INFO`, `FILE_BASIC_INFO` and `FILE_STANDARD_INFO` from that
  same handle. The fingerprint maps: volume serial number → device, file ID →
  inode, attributes (without `FILE_ATTRIBUTE_ARCHIVE`, which NTFS sets on
  rename) → mode, end-of-file → size, last-write time → mtime, change time →
  ctime. Proofs keep the Linux shape: content hash plus fingerprint, so a
  same-size edit or a replacement under the same name is detected.
- **NTFS only, fail closed.** The bound root's volume must report the `NTFS`
  file system: FAT/exFAT derive a file ID from the directory-entry position,
  which changes on rename and is reused. A volume that reports no file ID, or
  one wider than 64 bits (ReFS), gets no fingerprint either. A strong path must
  have only plain directories (no reparse point) on the root's volume as
  ancestors.
- **Root binding.** The bound root is held open without delete sharing, so it
  cannot be renamed or removed during an operation (NTFS also refuses to
  rename an ancestor of an open handle), and is revalidated by identity after
  the mutation lock is taken. The provider's undo namespace is
  `local-windows-v1:<volume>:<file id>:<attributes>` of that root.
- **Relocation token.** Move/Rename Undo uses the intrinsic token
  `local-windows-fileid-v1:<volume>:<128-bit file id>:<creation time>`. It
  survives a same-volume rename and content edits; a replacement is a new
  file ID. Linux keeps its xattr token.
- **Cross-process lock.** The Linux/macOS `flock` on `/` becomes a named mutex
  `Local\helm-local-namespace-v1`, released by the owning thread or abandoned
  when a process dies.
- **Streamed proofs.** Windows closes the written handle before reading the
  published file's fingerprint (NTFS may settle the last-write time at close)
  and accepts it only as the same volume, file ID and length.
- **Plain reasons.** A result Helm cannot prove reports "Undo is unavailable
  here: this location cannot prove the new item is unchanged" — no path, no
  internal error text.
- No new crate: `helm-platform` already depends on `windows` 0.61; the
  `Win32_System_Threading` feature is added for the mutex.

## Alternatives considered

- **Size and modification time** — rejected by ADR-0084: an edit within the
  timestamp granularity, or a same-size replacement, would be deleted by Undo.
- **Alternate data stream token, like the Linux xattr** — rejected: copying
  tools and some editors drop or carry streams unpredictably, and the file ID
  is already the identity NTFS maintains across rename.
- **`GetFileInformationByHandle` 32-bit serial + 64-bit index** — rejected in
  favour of `FILE_ID_INFO`, which states the full ID and lets ReFS be refused
  instead of truncated.

## Consequences

### Positive

- Copy, Move and Rename within one volume, Multi-rename, New folder and New
  file are undoable on local NTFS; overwrite backups work as on Linux.
- Windows now hides owned undo backups in listings (a name-encoding bug that
  compared UTF-8 with UTF-16 marker bytes was fixed on the way).

### Negative

- Like Linux, files up to 64 KiB copied with a proof stream through Helm
  instead of `CopyFileEx`.
- Directory renames are not fsynced on Windows (`std` cannot open a directory
  for flushing); NTFS journals them.
- The Linux bounded recovery scan is ported without symlink roots: on Windows
  it walks only the bound root's volume and never follows reparse points.
- ReFS, FAT/exFAT and network shares keep Undo unavailable.

## Amendment (2026-12-28)

A root that reports no usable file ID (some network servers, FAT/exFAT, ReFS) is
still bound: it gets an unproved identity, is held open like any other root, and is
never treated as NTFS. Copy, move, rename, delete and new folder work there; only
Undo stays unavailable. Before this, binding refused such a root, so every write to
it failed with "the root has no stable identity".

On a network share that does not answer `FILE_ID_INFO`, the 64-bit file index from
`GetFileInformationByHandle` identifies entries for the checks of a reviewed sync
([ADR-0153](0153-directory-sync-requires-a-reviewed-execution-plan.md)). It does not
arm Undo: such a server was seen to report a stale change time after an edit. The
hidden attribute is ignored on network shares, because servers derive it from a
leading dot, which Helm's temporary names have.
