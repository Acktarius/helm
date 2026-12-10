# 0187. Unpack and archive test are engine jobs with strict containment

- **Status**: Accepted
- **Date**: 2026-12-10
- **Area**: helm-vfs / helm-ops / helm-core / helm-api / frontends
- **Related**: [archive-unpack-and-7z-pack](../../openspec/changes/archive/2026-12-10-archive-unpack-and-7z-pack/),
  [ADR-0030](0030-pack-job-format-from-destination-extension.md) (pack job),
  [ADR-0031](0031-rar-behind-default-off-unrar-feature.md) (RAR),
  [ADR-0084](0084-global-undo-is-one-durable-operation-slot.md),
  [ADR-0186](0186-undo-is-a-bounded-lifo-stack-with-provable-redo.md)

## Context

Helm could browse `.zip`, `.tar`, `.tar.gz`/`.tgz`, `.7z` and (feature-gated) `.rar`
archives and pack the first four, but had no Unpack (TC `Alt+F9`), no integrity test
(TC `Alt+Shift+F9`) and no `.7z` output. Extraction is where archives become hostile:
member names can climb out of the destination (zip-slip), point through links, or
inflate far beyond their stored size.

## Decision

1. **Unpack is a `helm-ops` job over the VFS, not a separate extractor.**
   `JobRequest::Unpack { sources, destination, each_to_separate_subdir,
   preserve_paths, filter }` plans every member as an ordinary copy item, so
   conflict parking, byte progress, pause/resume/cancel, journal recovery and the
   undo stack (`UndoOrigin::Unpack`) are the copy runner's, unchanged. It works on
   any provider pair (local, SFTP, nested archives).
2. **Containment is decided before any write.** Member paths are normalized
   (`\` → `/`, leading `/` stripped) and refused as typed per-item errors
   (`PathTraversal`, `LinkRefused`) for `..`, drive prefixes, NUL bytes and links
   that leave the root; the target is re-checked at execute time. A non-archive
   source refuses the **whole batch** before a job id exists. Planning and
   extraction keep the default expansion-ratio guards.
3. **One decoder pass per archive.** `helm_vfs::ArchiveWalk` decodes each archive
   once on a worker thread and hands members to the runner in planned order
   through a rendezvous channel; members larger than one chunk are teed to a
   spooled temp file so a reopen (for example after recovery) does not re-decode.
4. **TestArchive is read-only and leaves undo alone.** `JobRequest::TestArchive`
   streams members through `verify_archive` into a sink (7z reads a seekable OS
   file when the provider has one), never writes, and keeps a bounded report
   (64 failures, 1024-char diagnostics, overflow count) with the job record. It
   neither arms undo nor clears redo. RAR integrity testing is a typed
   `Unsupported`.
5. **`.7z` is a pack destination** via the pure-Rust `sevenz-rust` writer, with the
   same staging and atomic publish as the other formats. RAR creation stays refused.
6. **One surface for all frontends.** `file.unpack` (`Alt+F9`) and
   `file.archive_test` (`Alt+Shift+F9`; answers `JobQueued` so a frontend can open
   that job's report); additive `JobSubmission::Unpack`/`TestArchive` for
   explicit paths (`helm-cli unpack`, `helm-cli archive-test`); the report is
   `Observation.archive_test` on the job's transfer detail. Journal format 16.

## Alternatives considered

- **Shell out to OS tools or extract outside the engine** — rejected: loses conflict
  handling, undo, progress and cross-mount unpack.
- **Open the archive per member** — rejected in review: it re-reads and re-inflates
  the archive for every member and cannot cancel or report progress during inflate.
- **Disable the ratio guards while planning** — rejected: a bomb could fill the
  destination before the job noticed.
- **Selection-based paths only for the CLI** — rejected: the CLI could not unpack
  archives from several folders as one batch; it uses the existing `SubmitJob` seam.

## Consequences

### Positive

- Unpack has the same conflict, undo, cancel and recovery behaviour as Copy, and
  zip-slip / link escapes are refused with typed errors in every frontend.
- Archive tests never touch the destination, the undo stack or the redo stack.

### Negative

- Members larger than one chunk cost temp-disk space equal to the largest member.
- The destination link check is not atomic with the create (same class as Copy;
  needs a no-follow create path in the local provider).
- Unpack progress can double-count after a park/pause resume.

### Neutral

- RAR stays read-only: browse and unpack with the `unrar` feature, no test, no pack.

## References

- Archive: openspec/changes/archive/2026-12-10-archive-unpack-and-7z-pack/
- Specs: openspec/specs/archive-unpack/spec.md, openspec/specs/archive-pack/spec.md,
  openspec/specs/operation-engine/spec.md, openspec/specs/frontend-api/spec.md,
  openspec/specs/keymap/spec.md
