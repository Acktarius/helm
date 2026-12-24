# 0216. Replace, merge and undo files in groups, and learn worker counts while running

- **Status**: Accepted
- **Date**: 2026-12-24
- **Area**: Local Provider / Operations Engine / Undo / Windows
- **Related**: ADR-0014, ADR-0116, ADR-0150, ADR-0186, ADR-0195, ADR-0215

## Context

After ADR-0215, a job of plain small files was close to what Windows allows. Three kinds of work were not:

- **Replacing files.** Each one went alone, with several waits for the disk. 5,000 files took 43 s where `robocopy`, which keeps nothing to undo, took 2 s. Undoing it searched the whole drive for the old files.
- **Moving a folder onto one of the same name.** Even on one drive, Helm copied every file and deleted the originals.
- **Undoing moves.** Files went back one at a time, each under a lock that covers all drives.

Worker counts were fixed numbers measured on one computer.

What NTFS does was measured first, because it decides the rest:

- One thread at a time can change a folder. Threads that queue for that inside NTFS lose far more than their turn: renaming 2,000 files in one folder takes 0.9 s with one thread and over 10 s with several. It is enough that one renames while another creates.
- Waiting for the disk to store one small file costs 1.2 ms. Renaming it costs 0.4 ms.
- Making a file with its final size costs a quarter less than growing it.
- For 15 seconds after a name becomes free, a file that takes it is given the creation time of the one that was there.

## Decision

1. **Overwrites run in groups.** Up to 64 siblings are recorded in the journal with one wait for the disk, set aside, and then the new files take the free names like any others. Their markers (ADR-0116) are not forced to disk one by one. The journal names the owner, so recovery repairs a marker that a power cut emptied, cut short or partly zeroed: every byte that is there must be the expected one or zero.
2. **On one drive a folder merge renames.** Files, and whole subfolders that the target lacks, get their new path. The folders this empties are removed with the existing "remove if empty" step, so one that still holds a skipped file stays. All folders of a job are planned together. `VfsProvider::may_move_by_name` says when it can work; a wrong yes ends in the ordinary copy and delete of that item.
3. **One thread at a time works in a folder, and threads spread over folders.** The wait is in Helm (`RenamingFolders`, always taken before the mutation lock). Undo plans are reordered so that neighbouring steps are in different folders. The file that comes back and the one that was moved over it are one unit: a stop comes between pairs, not inside one.
4. **Renaming an open, checked entry to a free name needs only the shared mutation lock.** The routes that go by path keep the exclusive one.
5. **An entry's file ID proves an undo, not its creation time or its folder.** NTFS changes part of the ID each time it reuses a record. Undo used to refuse a move onto a name that had just been freed.
6. **Worker counts start from the kind of drive and are then learned.** Hard disk and USB 2, network 4, SSD up to 8, with the limits NTFS sets (4 for copies, 3 for other changes). A long job tries its neighbours' counts and keeps the fastest.
7. **Moves between drives overlap:** the removals of one group run beside the copies of the next.
8. **Clearing old backups is grouped** and takes one pass over what is known.
9. **An undo waits for the disk once per 256 steps** instead of 64 (ADR-0215). Steps are still checked and recorded one by one, and a stop still comes between two files.

## Alternatives considered

- **No markers, or one per folder.** It would save about a tenth of a replacement. The markers hide Helm's files in listings and find a backup again after its folder was moved, so both would need another way first.
- **Forcing every marker to disk.** That is the 1.2 ms per file this removes. The journal already holds the same facts.
- **Letting several threads rename in one folder.** Measured many times: always slower.
- **Setting file times later, or with cheaper calls.** No gain.
- **Turning off short 8.3 names.** Helm must not change how a drive is set up. It is worth about 30 % on drives that still make them; see `performance-plan.md` § 1.9.

## Consequences

### Positive

- Replacing and merging are 5 to 10 times faster, their undo 2 to 4 times. Numbers: [`performance-plan.md`](../performance-plan.md) § 1.9.
- Skipping one file in a merge no longer leaves the others behind.

### Negative

- After a power cut, up to 64 files may wait under their backup names until recovery puts them back. A resumed undo looks at up to 256 steps again. An older Helm that takes over an undo after a power cut expects at most 64: it reports the others as "file changed" although they are done.
- A merge that is cancelled leaves its files in two folders, like any other half-finished move. Undo brings them back.

### Neutral

- Journal and `helm-api` formats are unchanged. A journal of this version can hold the "remove if empty" step in a plain move.
- Very large replaced files still cannot be undone: their proof would mean reading them completely.
