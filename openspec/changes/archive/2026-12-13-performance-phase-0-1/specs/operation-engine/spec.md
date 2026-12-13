# Operation Engine — Performance Phase 0 & Phase 1 Delta

## ADDED Requirements

### Requirement: Job-scoped identity and per-parent capability checks
The operation engine MUST validate mounted provider undo identity at job start and only re-validate when provider routing changes or at batch/serial boundaries outside the jobs lock, rather than probing every mounted drive twice per item. It MUST reuse resolved per-parent provider capabilities within a job while preserving fail-closed refusal if a mount changes mid-job.

#### Scenario: Multi-file copy probes provider identity O(1) times per routing revision
- **WHEN** a durable job copies N independent files inside one destination folder without mount table changes
- **THEN** `stable_undo_identity` is invoked a bounded constant number of times (independent of N) and never while holding the queue-wide jobs lock
- **AND** changing the mount table mid-job invalidates the cached identity and refuses undo binding fail-closed

### Requirement: Proof-producing local small-file fast copy with timestamp preservation
When a local copy requests a strong mutation proof and falls within the small-file threshold, `LocalProvider::fast_copy` MUST copy using a single source open, reusable buffer, in-memory BLAKE3 proof calculation, staged publication, and preserved source last-write timestamp without falling back to generic streaming.

#### Scenario: Durable small-file copy produces a valid undo proof and preserves mtime
- **WHEN** a durable job copies a regular local file within the small-file limit
- **THEN** `fast_copy` succeeds with `Some(MutationProof)` matching the destination content
- **AND** the published file preserves the source's last-write time and remains undoable

### Requirement: Cancellable delete scan and linear watch/trash scaling
Recursive delete planning MUST observe its stop/cancel predicate during traversal. Watch-patch batches over large listings MUST resolve names in O(k + n) rather than O(k * n). Linux Trash receipt discovery MUST index before/after inventories once per group rather than scanning per item.

#### Scenario: Cancelling a recursive delete scan stops promptly
- **WHEN** the cancel predicate becomes true during `scan_delete`
- **THEN** traversal stops without walking the remaining subdirectories
