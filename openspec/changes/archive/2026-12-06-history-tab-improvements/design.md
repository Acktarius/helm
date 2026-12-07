## Context

Master `50d3f97f` added Clear history / dismiss, durable issue acknowledgement (journal format 10),
14-day expiry and a 50-job cap. What it left:

- `crates/helm-ops/src/journal.rs`: `RETAINED_FINISHED_JOBS = 50`, `HISTORY_RETENTION_MAX_AGE_SECS`
  (14 d, `pub`, re-exported from `lib.rs`), `AUTO_COMPACT_FINISHED_THRESHOLD = 100` are constants;
  `should_auto_compact_on_open` and `compacted(records, now)` use them; runtime compaction
  (`begin_compaction`, driven from `engine.rs` ~2397) only reacts to file size. `Journal::open_at(path, now)`
  is the time-injected test entry; `compact_at(now)` the synchronous one.
- `Record::Retired` keeps the trimmed request (first path of each list, `RetiredTotals::source_count`),
  conflict/error policy, state, counters (`failures: u64` only), finish time and issue ack.
  Per-file failures are lost at compaction; recovered `JobRecord`s also start with
  `failures: Vec::new()` (`engine.rs` ~2765), so `Query::JobErrors` is empty after any restart.
  Before compaction the journal does hold `Item` + `Finished { outcome: Failed }` but no reason text.
- `Query::QueueWindow { view, offset, len ≤ 128 }` → `QueueWindow { jobs: Vec<JobInfo>, total,
  order_generation }`; History sorts by `terminal_sequence` desc then id desc (`engine.rs` ~4438).
  `JobInfo` has `verb: String`, state, counters, `finish_time` (ms) and no paths; paths come per job
  from `TransferDetail` → `RouteSummary`.
- No resubmit command. `Engine::submit(JobSpec)` and `RequestRecord::to_request` exist.
- No generic reveal. `reveal_vcs_path` (`crates/helm-core/src/workspace/git_changes.rs` ~416) navigates
  to a parent, waits up to 5 s for the listing, then `set_cursor_to_basename`.
- Hosts open the journal in `attach_queue_engine` (desktop `state.rs` ~867, TUI `state.rs` ~545,
  CLI `lib.rs` ~10852) after the settings store is loaded.
- Desktop `apps/helm-desktop/frontend/src/queue/JobPanel.tsx` (`HistoryRow`), `store.ts`
  (`refreshQueueWindow`, `historyWindow`), `drawerPaging.ts`, styles in `styles/base.css`
  (`.job-panel__*`). TUI `apps/helm-tui/src/app.rs` `draw_jobs_shell` / `query_queue_window`.
- `openspec/changes/elevated-operation-retry` (proposed, not started) also needs durable failure
  evidence; it will build on the record added here.

## Goals / Non-Goals

**Goals:** durable failed items; user-set retention; core-side History filter + status counts; retry
as a linked job; reveal source/destination; desktop History redesign (mockup A,
`design/history-tab/a-strip.html`) with full keyboard use; TUI and CLI parity.

**Non-Goals:** a general action log; resuming cancelled jobs; storing every source path of a job;
retry of undo, archive pack/extract, split/combine; elevation (stays with `elevated-operation-retry`);
persisting filter state across restarts.

## Decisions

1. **One `FailedItems` record per terminal job, new format version (12).**
   `Record::FailedItems { version: u16, job, items: Vec<FailedItemRecord { source: Option<PathRecord>,
   target: PathRecord, reason: String }>, total: u64 }`, appended and synced before the `Terminal` record
   when the job has failures; capped at 1,000 items (`FAILED_ITEMS_RECORDED_MAX`). Declared lazily like
   format 9/10/11 (`RETRY_HISTORY_FORMAT_VERSION = 12`; format 11 is the transfer-options format from
   `transfer-filters-verify-and-throttle`). Compaction copies it next to the job's `Retired`
   record. Recovery fills `JobRecord.failures` from it and sets a `failure_details: Recorded |
   Unavailable` flag; `Unavailable` when a failed job has no record (older journal).
   *Why not keep `Item`/`Finished` records:* they carry no reason and compaction exists to drop them.
   *Alternative rejected:* inline the list into `Terminal` — makes the hot terminal record large and
   changes an existing record's shape.

2. **`RetentionPolicy { keep_jobs: u32, keep_days: Option<u32> }` in helm-ops.**
   Constants become `RetentionPolicy::DEFAULT` (1,000 jobs, 90 days). `Journal::open_with(path, policy)`;
   `open`/`open_at` keep their signatures and use the default so tests stay deterministic.
   Open-time triggers: finished jobs > `keep_jobs`, any unpinned finished job older than `keep_days`,
   dismissals, size (unchanged). `AUTO_COMPACT_FINISHED_THRESHOLD` is removed (was 2× the cap; with a
   user-set cap, "more than the cap" is the right trigger and compaction is cheap at these sizes).
   `Engine::set_history_retention(policy, dry_run) -> RetentionOutcome { removed }` counts or compacts
   synchronously through the existing compaction path (skipped-while-undo-submits rule kept: it returns
   a typed `Busy` and the frontend retries on the next settings save).

3. **Settings `[history] keep_days = 90, keep_jobs = 1000`** in `crates/helm-core/src/settings.rs`
   (`HistorySettings`, serde defaults, range validation with typed error naming the range). Hosts read
   it before `attach_queue_engine` and pass the policy. `Command::UpdateSettings` gains
   `history_keep_days` / `history_keep_jobs` and a `dry_run`; core dispatch calls
   `set_history_retention` after a successful save. CLI `settings set history.keep_days 30 [--dry-run]
   [--json]`.

4. **Filtering lives in `Engine::queue_window`.**
   `QueueView::History` gains `filter: Option<HistoryFilter { status: Option<StatusGroup>,
   kinds: Vec<OpKind>, path: Option<String> }>` on the query (serde-default, absent = today).
   `OpKind` is derived from the request variant (one `fn op_kind(&JobRequest) -> OpKind` in helm-ops,
   shared by `JobInfo`). Path matching lowercases once per query and checks first source, destination
   and recorded failed items. Counts (`HistoryCounts { problems, completed, cancelled }`) are computed in
   the same pass over terminal records (History ≤ 100,000 summaries; one linear pass per window request
   is within budget — a count is an O(n) scan the engine already does to sort). `QueueWindow` gains
   `counts: Option<HistoryCounts>`.

5. **`JobInfo` additions** (all `#[serde(default, skip_serializing_if)]`): `kind: Option<OpKind>`,
   `source: Option<PathDisplay { path, count }>`, `destination: Option<String>`, `retry_of: Option<u64>`,
   `retried_as: Option<u64>`, `retry: Option<RetryAvailability>`
   (`Available { covered, total } | Unavailable { reason: RetryRefusal }`). Paths come from the stored
   request (`RouteSummary` logic reused, not duplicated). Links are journaled: the retry job's
   `Submitted` record gains `retry_of: Option<u64>` (format 12); `retried_as` is derived on load from
   the newest job naming it.

6. **Retry rebuild per operation** in helm-ops (`fn retry_request(original: &JobRequest, items:
   &[FailedItem]) -> Result<JobRequest, RetryRefusal>`):
   copy/move → new `JobRequest::TransferPairs { op: Copy | Move, pairs: Vec<(VPath, VPath)> }`
   (journaled in format 12), each pair planned with `CopyTo`/`MoveTo` semantics. Needed because failed
   files deep in a copied tree have different target folders, while `Copy`/`Move` take one destination
   and `CopyTo`/`MoveTo` take one pair. Delete/trash → `Delete`/`Trash` on the failed paths;
   attributes → the same `ChangeAttributes` on the failed paths; rename / mkdir / create file → the
   single item again; multi-rename → `MultiRename` with the failed pairs.
   Archive (pack)/split/combine/undo → `Unsupported`. Policies copied from the original.
   `Command::RetryFailed { job, dry_run }` → `RetryOutcome::Submitted { job, covered, total } |
   DryRun { items } | Refused(RetryRefusal)`.

7. **Reveal in helm-core**, generalised from `reveal_vcs_path` into
   `workspace::reveal::reveal_path(side, parent, leaf) -> RevealOutcome { Revealed | ParentOnly { missing } }`
   with the git/svn call sites switched to it (no behaviour change for them). `queue.reveal
   { job, which, pane? }` resolves the path from the job row, picks the pane (source → active,
   destination → other), and walks up to the nearest existing ancestor when needed. Unavailable
   location → `CommandError` naming the location; panes untouched.

8. **Desktop History**: rebuilt in `queue/HistoryTab.tsx` (new) with pure helpers in
   `queue/historyGroups.ts` (day headings from `finish_time`, local zone, injectable `now`) and
   `queue/historyFilter.ts` (filter state ↔ query). `JobPanel.tsx` keeps the drawer shell and Active.
   Visual source of truth: `design/history-tab/a-strip.html` (layout, spacing, roles); tokens from
   `styles/tokens.css` only (the `no-color-literals` test stays green). New styles in
   `styles/history.css` imported like `folderTree.css`. Phosphor glyphs needed beyond the vendored set
   (trash, funnel if used) are added via `design/identity/icons/phosphor/` + the vendor script.
   Settings → General gets the History group with the lower-value confirmation.

9. **TUI**: History keys `f`, `t`, `/`, `R`, `S`, `D` added to the History branch of the jobs key
   handler only; conflict keys untouched. Day headings rendered as non-selectable list items.

10. **CLI**: `queue history [--status problems|completed|cancelled] [--type <kind>]... [--path TEXT]
    [--offset N] [--limit N≤128] [--json]` over `QueueWindow`; `queue retry <job> [--dry-run] [--json]`;
    `queue reveal <job> --source|--destination [--pane left|right]` (in a one-shot invocation prints the
    resolved folder and item, in stdin/exec sessions drives the panes).

## Risks / Trade-offs

- [Format bump locks out older builds] → Same policy as formats 5–10; documented in the user guide.
- [Path filter misses later sources of compacted multi-source jobs] → Documented limit; failed items
  are matched, which covers the "what failed here" case.
- [Linear scan per History window with 100,000 summaries] → One pass with no allocation per row;
  each finished job keeps its lower-cased search paths (about 10–25 MB per 100,000 jobs) so the path
  filter stays under the 30 ms type-to-filter budget; `helm-cli bench` rows for path and status.
- [A retry runs with default transfer options] → Verify, per-job speed limit and file filter of the
  original copy/move are not carried over (verify support is checked per destination, and a retry
  names pairs across many folders). Documented in the user guide; follow-up: carry the options and
  check verify per pair.
- [Retry of move after a partial move] → Fresh planning re-reads the source; missing sources fail
  again with a clear reason instead of being skipped silently.
- [Lowering retention during an undo submission] → typed `Busy`, nothing removed, the save still
  succeeds and the next open or save applies it.

## Migration Plan

Additive API; new journal format declared lazily, so journals without failures or retries keep their
current format. Rollback = older build refuses a format-12 journal (as today with 11).

## Open Questions

None. Defaults A1–A13 from the brainstorm are recorded in the Forge session notes and reflected in
the specs.
