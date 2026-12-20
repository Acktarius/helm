# 0214. Compact `DeleteChildren` and `TrashChildren` requests in journal format 19

- **Status**: Accepted
- **Date**: 2026-12-20
- **Area**: Operations Engine / Journal / Workspace Throughput
- **Related**: ADR-0020, ADR-0021, ADR-0029, ADR-0195

## Context

Deleting or trashing a large single-folder selection (100,000+ files) previously materialized a `Vec<VPath>` of full paths under the workspace lock, checked Git-revision write eligibility and OS-trash reachability across every path, built a full `Row` vector and `RowsByName` map for operation capture (only to discard all but `MAX_CAPTURED_SOURCES = 4096`), and serialized every repeated parent segment into a multi-megabyte JSON journal line.

Directory transfers already avoided this overhead via `JobRequest::TransferChildren { operation, parent, names: Arc<[VfsName]>, destination }` (journal format 7).

## Decision

1. Add `JobRequest::DeleteChildren { parent: VPath, names: Arc<[VfsName]>, recursive: bool }` and `JobRequest::TrashChildren { parent: VPath, names: Arc<[VfsName]> }` to `helm-ops`.
2. Bump the queue journal format version to **19** (`DELETE_CHILDREN_FORMAT_VERSION = 19`).
   - Submissions encode `DeleteChildren` and `TrashChildren` through `RequestRef` using `NativeNamesRef`, borrowing `&[VfsName]` directly without allocating a `Vec<PathRecord>` or repeating `parent` per entry.
   - Replay validates that compact delete/trash records only appear at or after a format 19 declaration and carry nonempty valid leaf names (`valid_transfer_leaf`).
   - Compaction trims `Retired` `DeleteChildren`/`TrashChildren` records to their first representative leaf and original count, matching `TransferChildren`.
3. Route directory-pane `file.delete_permanent` and `file.trash` in `helm-core` through `ChosenTargets::Children { parent, names }`:
   - Check Git-revision refusal and OS-trash reachability against `parent` once when no nested mounts exist beneath `parent`.
   - Format multi-item confirmation labels in O(1) without expanding paths.
   - Bound operation capture to at most `MAX_CAPTURED_SOURCES` marked rows (plus the cursor and any matching pending-cut rows) without materializing 100k `Row`s.
4. Keep `JobRequest::Delete { targets, recursive }` and `JobRequest::Trash { targets }` intact for multi-folder selections (such as Find results) and direct CLI/API callers.

## Alternatives considered

- **Reusing journal format 7 (`CHILDREN_FORMAT_VERSION`):** Unsafe because older binaries that accept format 7 do not recognize `DeleteChildren` or `TrashChildren` request variants during replay.
- **Compressing the whole journal line:** Adds CPU overhead and breaks human-inspectable JSONL replay without fixing the workspace-side `Vec<VPath>` allocation and capture bottlenecks.

## Consequences

### Positive

- Eliminates 100k `VPath` and `Row` allocations under the workspace lock on directory delete/trash confirmation and submission.
- Reduces delete/trash journal submission records by ~5–10× and eliminates per-submission `PathRecord` allocation and native-overlay scanning.
- Keeps `TargetMatcher` and `job_using_path` O(1) per parent folder for compact delete/trash jobs.

### Negative

- Journals containing a `DeleteChildren` or `TrashChildren` record require a format-19-capable build to replay. Journals without those records remain readable at their existing declared format version.

### Neutral

- No `helm-api` wire schema changes are required; the compact forms remain internal between `helm-core` and `helm-ops`.
