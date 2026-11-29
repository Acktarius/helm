## Context

See `proposal.md` — Why and `docs/roadmap.md` §4 (R6 stages). Helm's VFS abstraction is sync and object-safe (ADR-0005), listings and Find results are bounded windows (ADR-0002 / ADR-0041), viewers stream without full-file load (ADR-0042), and all file mutations go through `helm-ops` with parked conflicts (ADR-0020 / ADR-0022). Comparison and synchronization build directly on these invariants.

## Goals / Non-Goals

**Goals:**
- Deliver three cleanly layered workflows (in-pane compare, file diff, recursive directory sync) that share core classification semantics and `FakeVfs` test harnesses.
- Enforce strict separation between **read-only inspection** and **explicitly confirmed mutation**, preventing partial scans or unreadable subtrees from ever causing data loss.
- Keep memory and frontend payloads bounded even across 100k+ entry trees and multi-GB files (P1).

**Non-Goals:**
- Automatic background two-way sync or continuous bidirectional conflict-history tracking (deferred to a separate future design per R6 stage 4).
- Inline text editing inside the Compare by Content viewer (diff viewer is read-only; users jump to F4 external editor if they want to edit).
- Saved recurring sync schedules or automatic cloud-sync daemon behavior.

## Decisions

1. **In-pane `Shift+F2` operates strictly on already-loaded listing rows.**
   - *Rationale:* Zero extra filesystem I/O, instant response even on slow SFTP/SMB shares. Matches entries by exact basename (case-insensitive only when both panes are on case-insensitive volumes). Marks unique files and strictly newer files (within a configurable 2-second FAT/SMB timestamp tolerance when desired; exact by default) in each pane's selection set. Never marks `..` or triggers mutations.

2. **Compare by Content (`DiffSession`) mirrors `ViewerSession` (ADR-0042 / ADR-0061).**
   - *Rationale:* Lives in `helm-core`, accessed via `Query::DiffWindow`, bounded by viewport range.
   - *Text vs binary:* Sniffs UTF-8/UTF-16/binary prefix. Text mode computes Myers/Patience line diff up to a configurable size cap (e.g., 32 MiB per file), exposing windowed aligned rows and hunk jump targets. Larger files or binaries stream chunked byte comparison reporting exact differing byte offsets and windowed hex diff rows without loading full files into RAM.

3. **Synchronize Directories (`SyncSession`) is a two-phase compare-then-apply workflow with plan digest binding.**
   - *Rationale:* Phase 1 walks both roots concurrently (bounded worker, cancellable) and stores compact per-relative-path records in core, queried by frontends in bounded windows. Metadata-only matches report `EqualMetadata` vs content-hashed `EqualContent` so users are never misled about verification depth.
   - *Apply safety:* When the user requests `sync.apply`, core computes a deterministic `SyncPlanPreview` (copy count, overwrite count, delete count, known bytes, skipped unreadable count, and a `plan_digest`). Execution requires passing back that `plan_digest` (same safety discipline as favorites import apply) and dispatches ordinary `helm-ops` copy/trash/delete jobs.
   - *Partial scan guard:* If a scan was cancelled or encountered unreadable directories/entries on the source side, asymmetric delete actions are automatically disabled and refused for any affected subtree.

4. **Shared streaming content verifier with `duplicates-and-checksums`.**
   - *Rationale:* Both R6 content comparison and R8 duplicate/checksum verification need chunked, cancellable VFS byte reading/hashing. Place the reusable chunked stream-compare/hash primitive in `helm-core` (or `helm-ops`) so both features share one tested, fault-injected implementation.

## Risks / Trade-offs

- [Huge directories in Sync could grow in-memory comparison tables] → Store compact interned/relative-path records with a configurable entry cap and explicit truncation status (never silently dropping entries and treating them as deletions).
- [Text diff on minified 30 MiB single-line files can be CPU-intensive] → Enforce line-length and work-unit budgets on text diff; degrade cleanly to binary/byte-offset diff with a clear banner when text-diff limits are exceeded.
- [Timestamp granularity differences across NTFS, ext4, FAT32, and SFTP] → Surface an explicit `ignore_date` and `timestamp_tolerance_secs` option (default 0s exact, common 2s preset for FAT/NAS) so users control comparison strictness transparently.
