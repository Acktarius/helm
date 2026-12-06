# 0178. Persist terminal execution summaries in format 13 and per-file outcomes in per-job sidecars

- **Status**: Accepted
- **Date**: 2026-12-06
- **Area**: Operation engine, queue journal, desktop/TUI/CLI Transfer Details
- **Related**: ADR-0177 (history failed items, journal format 12), `openspec/specs/queue-persistence/spec.md`,
  `openspec/specs/operation-engine/spec.md`, `openspec/specs/queue-ui/spec.md`

## Context

Opening Details on a finished job after restarting Helm showed `Unavailable` for elapsed time and the
succeeded/skipped/failed breakdown, and a blank Files table (`0 of N files`), because `queue.jsonl`
recorded only totals and failed items while per-file rows lived exclusively in memory. In addition,
elapsed time was derived from `now - execution_started_at` without freezing at completion.

Persisting per-file lists inline in `queue.jsonl` would require reading and deserializing hundreds of
file rows per finished job into memory on every startup (History defaults to 1,000 jobs and scales to
100,000), violating startup latency and memory budgets (P1).

## Decision

1. **Journal format 13 (lazy upgrade):** `Record::Terminal` and `Record::Retired` carry optional
   `elapsed_ms`, `files_succeeded`, `files_skipped`, and `files_failed` fields. Elapsed time is frozen
   in memory when a job reaches a terminal state and written to the journal. Format 13 is declared
   lazily on the first record carrying summary fields; older journals without them still open and
   honestly recover `ElapsedTime::Unavailable` and `split_known = false`.
2. **Per-job outcome sidecar files:** Finished jobs atomically write their retained settled file
   outcomes (up to `MAX_FILE_OUTCOMES_PER_JOB = 1,024` rows) once at terminal time to
   `<journal_path>.outcomes/<job_id>.jsonl`, managed inside `crates/helm-ops/src/journal.rs`
   (`outcome_store`) so `journal.rs` remains the sole module touching `std::fs`.
3. **On-demand bounded reads and disk cap:** `Engine::file_outcomes` serves from memory while rows
   are resident and otherwise streams only the requested page (`<= 128` rows) from the job's sidecar
   without holding the jobs lock across I/O. The outcomes directory is capped at 50 MiB (oldest job
   IDs pruned first), and outcome files are removed on history dismissal, clear, retention pruning,
   compaction, and orphan cleanup on open.
4. **Finished-job Details presentation:** `TransferDetails` omits live-only chrome (`Transfer speed`,
   `Remaining`, empty `Current file` bar, and the running-operation footer note) on terminal jobs,
   labels delete/trash/rename rows with their own verbs, and shows a plain-language explanation when
   no per-file rows exist (legacy jobs or pruned sidecars).

## Alternatives considered

- **Inline `FileOutcomes` records in `queue.jsonl`** — rejected (P1): bloats startup parse time and
  resident memory across hundreds or thousands of retained History jobs.
- **Stream per-file rows to disk during transfer execution** — rejected (P1): adds disk I/O inside
  the hot transfer loop and complicates out-of-order parallel batch settlement. Writing once at
  terminal keeps transfers untouched and matches `MAX_FILE_OUTCOMES_PER_JOB` (1,024).
- **Keep per-file rows in-memory only** — rejected by user: inspecting which files were deleted or
  copied after a restart is core to using History as an operational log.

## Consequences

### Positive

- Completed jobs keep frozen elapsed duration, outcome splits, and up to 1,024 per-file rows across
  restarts and journal compaction, served through the existing `helm-api` queries (`TransferDetail`
  and `FileOutcomeWindow`) with zero API breaks across desktop, TUI, and `helm-cli`.
- Zero startup overhead and zero hot-path transfer I/O overhead; sidecar storage is bounded at 50 MiB
  and cleaned up automatically with History.

### Negative

- Older Helm builds refuse a format-13 journal (consistent with earlier lazy format upgrades).
- Jobs touching more than 1,024 files persist only the newest 1,024 rows (`retained_from > 0`).

### Neutral

- Legacy pre-format-13 finished jobs continue to open without error and display an explicit note that
  individual file rows weren't saved.
