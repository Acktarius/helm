# 0218. Prove large copies by their identity, without reading them

- **Status**: Accepted; amends ADR-0084 and ADR-0150
- **Date**: 2026-12-26
- **Area**: helm-vfs / helm-ops
- **Related**: ADR-0084, ADR-0150, ADR-0186, ADR-0215, ADR-0216, finding F133

## Context

Undo of a copy deletes the copy, or puts the replaced file back. It may do that only when the file is still exactly what Helm wrote. The proof for that held a hash of the content together with what the file system knows about the file.

Helm sees the content only of files up to 64 KiB. Larger ones are copied by the operating system itself, which is the fastest way. So their copies got no proof, and Undo refused every copy that held one file above 64 KiB, although moves could be undone at any size. The old version of a replaced file stayed on the drive as a hidden backup that Undo could not use.

## Decision

1. **A file above 64 KiB is proved by its identity**: volume, file ID, attributes, size, modification time and change time (`MutationProof` scheme 5). Nothing is read, neither after the copy nor before an undo. Smaller files keep the content hash, which costs them nothing.
2. **The change time is what makes it strong.** The system sets it on every write and every change of attributes or dates. Setting the old modification date back, which ordinary programs do, moves it too. Size and modification time alone still never arm Undo (ADR-0084).
3. **The proof describes the file Helm wrote.** Its identity is taken under the private staging name and compared again under the final name. Everything but the change time, which the rename moves, must be the same.
4. **On Windows nobody may be writing.** NTFS may settle the times of a file only when its writer closes it. Identity is therefore only read through a handle that excludes writers. A file somebody has open for writing gets no proof, and Undo leaves it alone.
5. **Moving or trashing a large copy stays quick.** Undo can keep an older copy step usable after a later rename or Trash step is undone, by reading the file before and after. One operation reads at most 64 MiB of files above 64 KiB for that. Beyond it the older step is refused.
6. **Overwriting reads nothing extra.** When a file that an older step wrote is overwritten, Helm only checks that step's proof and notes the file's size and date. The backup goes back only as the very same file with the same size and exact modification time, and it lay hidden in between, so its content is not compared. After the undo the older step gets a new proof by identity, whatever the size of the file (finding F134).

## Alternatives considered

- **Hash large files while copying.** Helm would have to give up the system's own copy, and read the whole copy again before each undo.
- **Hash large files after copying.** Reads every copied byte a second time for an undo that hardly ever comes.
- **Use the relocation token of moves** (volume, file ID, creation time). It survives edits on purpose, so Undo would delete an edited copy.
- **Carry the older step over a rename by file ID, size and date.** An edit that keeps size and date would then be lost. A backup is different: nobody works in a hidden file (point 6).

## Consequences

- Undo works for copies of any size on local NTFS and on Linux. The backup of a replaced file is still limited by `ops.undo_backup_max_mb`.
- A program that sets the change time itself through a Windows call made for that, and keeps the size, is not noticed. Such tools are rare, and for small files the content hash still catches it.
- After copying a file above 64 MiB, renaming it and undoing the rename, the copy itself can no longer be undone. Undo says so and changes nothing.
- An older Helm does not know the new scheme and refuses those steps.
