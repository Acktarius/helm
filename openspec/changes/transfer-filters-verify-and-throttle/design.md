## Context

See `proposal.md` — Why. The relevant existing machinery:

- **Scan and plan.** `helm-ops::plan::scan` walks Copy/Move sources into a sorted, journaled plan before execution. Collisions are found there and re-checked at write time (`conflict-policy`). Explicit imports defer planning (`operation-engine`, deferred preparation).
- **Write contract.** Every write goes through a staged artefact and an atomic publish (ADR-0012). A failed chunk poisons the handle (ADR-0013). Checkpoints are item boundaries (`queue-persistence`).
- **Fast path.** `LocalProvider::fast_copy` (`crates/helm-vfs/src/local_fast_copy.rs`) uses reflink, `copy_file_range` or `CopyFileExW` in 64 MiB segments into the same staging artefact. It is gated by the large-file soak ratio.
- **Hashing.** `helm-ops` already streams CRC-32 and SHA-256 (`crc32fast`, `sha2`) for split/combine manifests. `duplicates-and-checksums` (in flight) plans to generalize this into shared streaming hasher helpers for checksum jobs and duplicate finding.
- **Patterns.** Find already validates and matches `exclude_files` / `exclude_folders` basename wildcards (max 64 patterns, 255 bytes, no separators or `;`) with `name_filter::BasenameExclusions` and `glob_match`. `find-ignore-rules-and-line-jump` uses `git check-ignore` itself and refuses to parse ignore files, so its rules only apply inside Git worktrees on local providers. That makes it unsuitable as a general transfer filter.
- **Time.** The engine has an injectable monotonic `Clock` (`engine.rs`). Its tests use stepped clocks. Rate/ETA sampling already runs on it.

## Goals / Non-Goals

**Goals:**
- Filter with a syntax Helm users already know from Find and TC users know from F5, with no I/O added to listing (P1) and truthful counts of what was left out.
- Verification that can never publish a bad copy, keeps conflict, undo and recovery semantics unchanged, and states plainly what it proves.
- Rate limits that are deterministic under a stepped clock, adjustable while running, and free when unused (soak copy-tree gate unchanged).
- Everything drivable through `helm-cli` with `--json` (P2).

**Non-Goals:**
- Gitignore semantics, path-anchored or `**` patterns, regex filters, size/date filters, or saved filter templates (TC "Define…") in this change. Deferred.
- A scan-only "preview what the filter selects" command. The dialog shows the parsed interpretation without I/O instead. Deferred.
- Uncached (O_DIRECT / `FILE_FLAG_NO_BUFFERING`) read-back. Read-back of a local file may be served from the OS page cache (see Risks). Deferred.
- Re-reading the source after the copy to detect a source that changed mid-copy. Verify proves the destination equals the bytes Helm read.
- Verification for pack, archive-writer destinations, checksum jobs, rename-only moves (nothing is copied), or multi-destination offload with a verification receipt (R27).
- Per-provider or per-host speed limits, time-of-day schedules, and read-side throttling of listing, Find or viewer I/O.
- Exposing per-file digests or writing a checksum manifest during copy (a natural follow-up via checksum-tools).

## Decisions

1. **Filter syntax reuses Find's basename vocabulary and matcher; the text form follows TC.**
   - Typed form: `TransferFilter { include: Vec<String>, exclude_files: Vec<String>, exclude_folders: Vec<String>, match_case: bool }`. Each pattern is a basename wildcard (`*`, `?`), validated by the same rules as Find (≤ 64 patterns per list, ≤ 255 bytes, no path separators or `;`). Case-insensitive by default.
   - Text form (dialog and `--filter`): `<includes> [| <excludes>]`. Items are separated by `;` or whitespace, and double quotes keep spaces. An exclude ending in `\` or `/` is a folder exclude. Example: `*.txt *.doc | *.bak node_modules\ target/`. Core parses it into the typed form, and the dialog shows the typed interpretation live as the user types. TC users keep their muscle memory, and Find users see the same rules.
   - The matcher (`glob_match`, `BasenameExclusions`) moves from `helm-core::name_filter` to `helm-vfs::name`, so Find and the scan share one algorithm. Find's behaviour is unchanged, guarded by its existing tests.
   - *Alternative rejected:* reusing find-ignore rules. They delegate to `git check-ignore` and only work in local worktrees, and that change refuses to add a pattern parser. A `gitignore`/`globset` dependency would add a second glob dialect that Find does not speak.

2. **The filter applies during the scan, with explicit semantics.**
   - Selected top-level folders are always roots and are never excluded themselves, matching Find. Selected top-level files and every descendant are subject to the filter.
   - A file is copied when it matches `include` (or `include` is empty) and matches no `exclude_files`. A folder matching `exclude_folders` is pruned before listing, so its contents are never enumerated.
   - When a filter is active, a folder is planned only if at least one copied entry lies beneath it. With no filter, today's behaviour (empty folders copied) is unchanged.
   - Excluded entries produce no plan items, no collisions and no undo effects. The plan carries `FilterCounts { files_excluded, folders_pruned, folders_not_created }` with bounded storage. Pruned folders' contents are unknown and are reported as such, not counted.
   - **Filtered move** never renames a whole selected folder, because that would carry excluded entries. It expands to per-file moves (rename where possible, copy-then-delete otherwise). Source folders are removed only when empty after the move, so a folder still holding excluded entries stays.
   - Filters never inspect content and add no metadata reads beyond the scan's existing ones.

3. **Verify checks the staged artefact before publication, through a new optional provider capability.**
   - New `Capabilities::staged_readback` and `WriteHandle::finish_after_check(check)`. The provider makes the staged artefact readable and hands the engine a bounded chunk reader. The engine hashes it and returns a verdict. On a match the provider publishes exactly as `finish_with_proof` does today. On a mismatch, a read error or an interrupt, it abandons the artefact and the destination stays as it was.
   - The source digest comes for free: the generic loop feeds every chunk it reads into a SHA-256 hasher. The hasher is the shared streaming hasher extracted from `split_combine.rs`, the same module checksum-tools uses. Whichever change lands first extracts it, and no second implementation exists.
   - Verification finishes before any overwrite backup is taken or any occupant is replaced. A verify failure therefore leaves the occupant, the undo receipt and the journal checkpoint exactly as a failed write would. Retry is safe and offered under the Ask error policy.
   - **Fast path:** verified items always use the generic loop. A reflinked copy shares extents with its source, so reading it back proves nothing about a write. Bytes that never pass through user space would need a second full source read anyway. The cost is losing `CopyFileExW` server offload and reflink for verified jobs. Unverified jobs keep the fast path, so the soak large-file gate is unaffected.
   - **Moves:** rename-based moves have no bytes to verify and report "not applicable". Copy-then-delete moves verify before publishing and delete the source only after a verified publish.
   - **Providers:** Local and SFTP implement staged read-back. Over SFTP the read-back re-downloads the staged remote file, roughly doubling transfer time for uploads, and the dialog says so. A destination without the capability (archive writers, any provider not advertising it) makes verify unavailable before a job exists, with a typed reason. It is not silently skipped.
   - *Alternative rejected:* verify after publish, as TC does, with rollback through the undo receipt. A known-bad file would be visible under its final name, and a rollback would race other processes and complicate recovery and conflict semantics.

4. **Rate limiting is a token bucket over the engine clock, consulted per chunk.**
   - `RateLimiter { rate, burst, tokens, last }` is a pure function of `Clock::now()`. `acquire(n, now)` returns `Ready` or `WaitUntil(instant)`. The balance may go negative (debt) so a chunk larger than the burst still passes, and the long-run average stays exact. Burst = max(rate × 250 ms, one 64 KiB chunk).
   - Every running transfer acquires from its job bucket (when set) and then from the global bucket (when set). The effective rate is the minimum. Parallel small items in one job share the job bucket.
   - Waiting parks on the job's control condvar with a deadline. Pause, cancel and a limit change wake it, so control stays bounded by one chunk. Tests inject a waiter that advances the stepped clock instead of sleeping, and assert granted bytes per stepped interval (work, not wall time).
   - A limit applies to bytes read and written by the generic loop, including verify read-back. Rename, mkdir and delete are never throttled.
   - Items started while any limit is in effect use the generic loop (64 KiB granularity). If a limit is set while an item is already on the fast path, its segment callback accounts each segment as debt. The average is honoured, with bursts of up to one 64 MiB segment, which is documented.
   - With no limit set, the per-chunk cost is one relaxed atomic load of the limiter generation. This keeps the soak copy-tree gate unchanged and is measured in the task's bench check.
   - Limits change at runtime: `SetJobSpeedLimit { job, limit }` (journaled, last wins) and the `transfer.speed_limit` setting. The setting is applied by core to the engine's global limiter on every successful settings update. Valid limits are off or 64 KiB/s to 100 GiB/s. Values are stored as bytes per second and accept `K/M/G` (1024-based) suffixes in CLI and text input.
   - Rate/ETA observation keeps measuring actual transfer work, so throttled jobs truthfully report the throttled rate. Time spent waiting on the bucket counts as transfer time, not pause.

5. **Options are part of the accepted request and the journal.**
   - `TransferOptions { filter: Option<TransferFilter>, verify: bool, speed_limit: Option<u64> }` is added to Copy, Move, CopyTo and MoveTo. Defaults reproduce today's behaviour.
   - The journal records options with the submission through the existing format-transition mechanism. Old journals recover with default options. Readers that do not know the new format refuse it instead of resuming filtered, verified or limited work without those guarantees.
   - The filter is applied once, at planning. Recovery resumes the journaled plan and does not rescan. A deferred-preparation import applies the recorded filter when it prepares.
   - The `transfer.verify` setting is the default Verify state for every Copy/Move built by core without an explicit choice: desktop and TUI dialogs, drops, paste, and `helm-cli copy/move` without `--verify` / `--no-verify`. Same truth everywhere (settings-ux rule 11).

## Risks / Trade-offs

- [Local read-back may come from the OS page cache, so verify may not detect a media write error] → State it in the user guide and dialog help ("checks the copy Helm wrote; a disk may still serve it from memory"). Uncached read-back is a deferred, platform-specific follow-up. Verify still catches provider, network, driver and Helm pipeline corruption.
- [Verify makes copies about 2× slower and disables reflink/offload] → It is off by default (setting), and the dialog states the cost. The soak gate is measured without verify, and a verify bench row is added for visibility, not as a gate.
- [SFTP read-back doubles network transfer] → Stated in the dialog. Verify is available but not default.
- [Filter text ambiguity for names with spaces or `|`] → Quotes are supported, the typed interpretation is shown live, and the typed lists are available in CLI and API. Find's existing ban on `;` in patterns is kept.
- [Throttle burst after a mid-item limit on the fast path (≤ 64 MiB)] → Documented. New items obey the limit at chunk granularity.
- [Rate limiting adds per-chunk overhead to unlimited jobs] → One atomic load. Verified by the existing copy-tree soak and a bench comparison in the tasks.
- [Moving the wildcard matcher across crates could change Find behaviour] → Pure move with Find's matching tests unchanged and green. No semantic edits.
- [Older Helm builds opening a newer journal] → Format transition: they refuse, as with deferred preparation.

## Open Questions

- Should the TC-style text form also accept TC's `>` saved-template references in the future, or should saved filters live with saved searches? Deferred with templates.
- Should a per-job limit also be offered on drops (no dialog), for example via the queue's Details right after submission? This proposal relies on the Details control.
- Is 64 KiB/s the right minimum limit for slow links, or should it be lower (TC allows any value)?
- Ordering with in-flight work: if `duplicates-and-checksums` lands first, task 1.2 only reuses its hasher. If the general `settings set --json/--dry-run` follow-up from `docs/settings-ux.md` has not landed, task 5.1 adds it. Confirm that this widening is acceptable or schedule the follow-up first.
