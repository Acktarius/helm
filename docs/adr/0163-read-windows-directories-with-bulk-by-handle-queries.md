# 0163. Read Windows directories with bulk by-handle queries

- **Status** Accepted
- **Date** 2026-12-03
- **Area** Local provider listing on Windows (`helm-platform`, `helm-vfs`)
- **Related** [ADR-0144](0144-desktop-initial-reads-wait-for-a-complete-sorted-snapshot.md)

## Context

The desktop holds the first rows of a folder until it has a complete sorted snapshot (ADR-0144). The time to enumerate the folder therefore becomes the "Reading folder…" wait.

On Windows, `std::fs::read_dir` fetches entries in small batches. Each batch waits on its own disk read when the directory index is not cached. Opening `S:\archive` (135,318 entries) with a cold cache took 5.4–7.6 s, and nearly all of that time was enumeration.

## Decision

On Windows, the local provider lists a directory through `helm_platform::dir_enum::BulkDirReader`:
- **Opening:** the directory handle is opened eagerly, so a bad path still fails from `list`.
- **Querying:** each `GetFileInformationByHandleEx` query (`FileFullDirectoryRestartInfo`, then `FileFullDirectoryInfo`) fills a 1 MiB buffer. No 8.3 names are requested.
- **Metadata:** the attributes, reparse tag, size and last-write time in each record are the entry's metadata. A symlink is a reparse point whose tag carries the name-surrogate bit, the same rule std uses.
- **Fallback:** if the first query is refused as unsupported (invalid parameter, not supported or invalid function), that directory is listed with `std::fs::read_dir`. Any other error is reported as before.

The reader, the record parsing and the only `unsafe` code live in `helm-platform`. `helm-vfs` maps the records into the unchanged `parallel_map`, staging-filter and liveness shell. Other platforms are unchanged.

## Alternatives considered

- **Keep `read_dir`:** about 6 s for a cold open of a huge folder.
- **`FindFirstFileExW` with `FIND_FIRST_EX_LARGE_FETCH`:** simpler, but 1.1–2× slower cold than the by-handle query, with one record copied per call.
- **Parallel enumeration of name prefixes:** measured slower (7.3–8.7 s cold). It also needs a merge step and cannot guarantee completeness.
- **`NtQueryDirectoryFile`:** equivalent speed, but it needs ntdll bindings the workspace does not have.

## Consequences

- **Positive:**
  - A cold open of `S:\archive` with `helm-cli` drops from 5.4–6.2 s to 1.17–1.28 s.
  - Entries are identical to `read_dir`: a parity test covers symlinks, junctions, hidden entries, Unicode names and pre-epoch times, and a full-listing check against `os.scandir` passed.
  - The CLI, desktop and TUI all benefit through the shared provider.
- **Negative:**
  - Each listing in progress holds 1 MiB until its stream ends.
  - Helm now owns the record parsing, bounds-checked to return `InvalidData` rather than panic.
  - Warm opens are unchanged (about 0.6 s end to end), because sorting and row building now dominate.
- **Neutral:** code that walks directory trees by calling `read_dir` directly (copy planning, quarantine scans) is unchanged.

## References

- [Archived OpenSpec change](../../openspec/changes/archive/2026-12-03-windows-bulk-directory-enumeration/proposal.md)
- [Spec: local-provider](../../openspec/specs/local-provider/spec.md)
- [Measurement report](../reports/windows-bulk-enumeration-2026-12-03/README.md)
