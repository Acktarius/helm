# TUI predecessor reconciliation

Verified October 8, 2026 for task `1.1-predecessors`, against HEAD
`12958a372c209e3f57bb9aa2f25cb787dd02003e` on `workspace-tui-redesign`.
The dependency gate for order 9 is satisfied: Favorites (8b), Find (8a),
network recovery (8), and orders 5–7 are completed, synced and archived.
This record reconciles their contracts; it does not claim that the new TUI
presentation or its product loops have been implemented.

## Verified archive and commit chain

[The delivery plan](../../../design/workspace-refresh/PLAN.md) fixes the
sequence below. Each archive exists, each archived `tasks.md` has no unchecked
tasks, and `git merge-base --is-ancestor <commit> HEAD` returned zero for every
listed archive commit.

| Order | Archived change | Archive commit |
| --- | --- | --- |
| 5 | [Operations](../archive/2026-09-09-workspace-operations-redesign/proposal.md) | `bd7ae176` |
| 6 | [Network browser](../archive/2026-09-13-workspace-network-browser/proposal.md) | `aff30881` |
| 7 | [Network connections](../archive/2026-09-14-workspace-network-connections/proposal.md) | `79eec8d5` |
| 8 | [Network recovery](../archive/2026-09-19-workspace-network-recovery/proposal.md) | `90a936fa` |
| 8a | [Find](../archive/2026-09-30-workspace-find-redesign/proposal.md) | `24e45c39` |
| 8b | [Favorites](../archive/2026-10-07-workspace-favorites-navigation/proposal.md) | `12958a37` |

The archive commits for orders 5–8a include main-spec synchronization. Favorites
synced its main specs in `6130790a` (`feat(favorites): add durable search and pane
navigation`), received revision/remote-path audit fixes in `4e02d31c`, then
archived in `12958a37`. Both preceding Favorites commits are also ancestors of
HEAD. Its archive proposal links ADR-0119 and ADR-0120; Find links ADR-0117 and
ADR-0118. The final
[TUI handoff](../../../design/workspace-refresh/TUI.md) describes both deliveries.

## Queue and operation observations

[Queue UI](../../specs/queue-ui/spec.md) and
[frontend API](../../specs/frontend-api/spec.md), especially “Typed operation
observation is bounded and frontend-neutral,” govern the shared data consumed by
terminal activity, Active/History, details and conflict presentation.

- `Query::QueueSummary` returns a fixed-size digest with authoritative active and
  history totals, state counts, at most two featured job IDs, the separate full
  unreviewed-issue count and order generation. Featured IDs alone do not count
  every issue. Render one job's own progress beside its label; do not invent a
  blended queue percentage from unrelated operations.
- `Query::QueueWindow` separates `QueueView::Active` and `History`, with a total
  and order generation for that view. Active prioritizes awaiting decision,
  recovered awaiting resume, running, paused and queued work; History uses stable
  terminal order. Byte updates must not reorder rows. Preserve focus and pending
  actions by job ID when membership changes.
- `Query::TransferDetail` returns `Observation`: route, actual phase/work units,
  known or unknown totals, current-item progress, file-outcome counts, optional
  measured timing and a job generation. Details must distinguish overall from
  current-file progress and transfer completion from actual terminal completion.
  `Query::FileOutcomeWindow` and `JobErrors` supply bounded visible detail;
  expired/unavailable detail must not appear as pending or successful work.
- Queue/file-outcome row windows require explicit lengths, accept count-only
  zero lengths and reject more than 128 rows. Query lengths for terminal content
  follow the final visible viewport. `JobUpdated` invalidates observations;
  missed events are recovered by querying, without rebuilding facts from events
  or refreshing file listings solely because a job changed.
- Keep state-valid pause, ordinary resume, `ResumeRecovered`, conflict review and
  job-scoped cancel. Startup recovery never resumes automatically. Issue
  acknowledgement addresses the observed issue version and cannot erase newer
  issues. Undo remains governed by `Query::Undo` and its actual refusal reason.

The incumbent [helm-tui spec](../../specs/helm-tui/spec.md) still names
“aggregate queue progress.” The [redesign delta](specs/helm-tui/spec.md) moves
activity to bounded authoritative observations and separately named jobs. Retain
the existing scenarios for active-only progress, parked-work priority, unknown
totals and unavailable writes while implementing this final shared contract.
Desktop drawer/modal geometry does not prescribe terminal geometry.

## Typed routes, attempts and recovery

[Frontend API](../../specs/frontend-api/spec.md) and
[remote recovery](../../specs/remote-recovery/spec.md) retain separate file,
catalogue and unavailable route meanings. `PaneRoute` is defined in
[`routes.rs`](../../../crates/helm-api/src/routes.rs), not inferred from a path
label. Network/server windows retain their 64-default/256-maximum and count-only
contract; file-only actions cannot treat them as the former directory listing.

Saved connections have stable record IDs. The
[attempt contract](../../specs/connection-attempts/spec.md) caps pending attempts
and subscribers per attempt at 32 each, with 128 retained terminal results.
`Query::ConnectionAttempts` and
`ConnectionAttempt` expose the shared coordinator's bounded typed snapshots,
stages and distinct connect/open/save/keychain outcomes. A connection can succeed
while opening or saving fails. Pending/terminal observations expose identity and
generation without secrets; terminal windows default to 64 and cap at 128.
Background completions must remain attached to captured pane/tab/route intent.

`PaneRoute::Unavailable` retains endpoint, relative folder, cause and intended
cursor/selection/scroll. Any last-loaded rows are bounded stale context and
cannot accept file actions. Persisted state carries destination/basename intent,
not cached rows or EntryIds. Deliberate disconnect stays disconnected until an
explicit Connect. Missing credentials, rejected trust, unreachable host, missing
folder and access denied need different actions; none permits a guessed local
replacement or silent authentication loop.

`Query::RecoverySnapshot` and `RestoreSnapshot` provide shared recovery/restore
observations. Recovery-reference windows default to 64, cap at 128, support
count-only reads and reject oversized requests. `Observation::waiting` refers
to an actual provider-owned retry only while execution is suspended on it.
SFTP Stop retrying names the shared-attempt/affected-job scope; ordinary Cancel
remains job-scoped. SMB offers remount with the job's real failed/attention
outcome, without an offset-resume promise. The terminal adds no retry scheduler.
First-seen trust, changed-key refusal and secret-clearing behavior remain intact.

## Find handoff and legacy wording to reconcile

[Find files](../../specs/find-files/spec.md),
[frontend API](../../specs/frontend-api/spec.md) and the September 30
[handoff](../../../design/workspace-refresh/TUI.md) require `Query::FindStatus`
for running/stopped/exhausted/failed outcome and coverage, and `Query::FindResults`
for bounded refined pages with stable session/hit IDs. `find.set_cursor` and
`find.jump {session, hit}` address those identities, not whichever row currently
occupies an old index. Replaced sessions refuse stale actions. Refinement and
sort operate over the collected core set without another walk. Preview and
paged skipped reasons retain their bounds and identity.

Typed criteria include scope/provider-qualified roots, name/content modes and
independent case rules, exclusions, kind/type/size/date/hidden/depth controls.
Saved/recent queries and commands return criteria without starting a search;
recent criteria recording remains opt-in. Outcome and skip coverage determine
Complete/Stopped/partial messages, never the visible hit count. Advanced,
Saved/recent, preview and coverage presentation are order 9 work.

Feed-to-listbox places a flat full-path Find-results overlay over the addressed
tab's still-living real directory session. Selection, sort and quick filter are
no-ops over that overlay; actions resolve the hit's full path. `find.close_results
{tab?}` removes only that tab's overlay, preserves its directory state/history
and keeps the shared search. An unknown explicit tab fails without retargeting.
Expose Close Find Results through Commands. TUI Alt+F7 remains hide/resume;
Escape retains cancellation, rather than adopting desktop Escape-to-hide.

The main `helm-tui` spec has legacy `Query::Find`, absolute-highlight/index jump,
and legacy-query resume/cancel wording under “Search results remain bounded and
core authoritative,” “Search result navigation and actions preserve ownership,”
“Alt+F7 hides and resumes while Escape cancels,” and resize preservation. Current
[`app.rs`](../../../apps/helm-tui/src/app.rs) already reads `FindStatus` and
`FindResults` in `query_find` and dispatches stable-hit actions. Reconcile
those requirement/scenario words with the current typed contract during the
Find implementation/spec update; retain every bounded-window, hidden polling,
ownership, successful-jump landing, failed-action, hide/resume, cancellation and
resize scenario. Legacy index adapters do not authorize new terminal actions to
discard stable-hit identity.

## Favorites and folder navigation

[Hotlist store](../../specs/hotlist-store/spec.md),
[folder navigation](../../specs/folder-navigation/spec.md) and
[frontend API](../../specs/frontend-api/spec.md) are synced authoritative
contracts. [`helm-api`](../../../crates/helm-api/Cargo.toml) is 0.2.0 with the
explicit breaking paged Hotlist/stable-ID change; bundled consumers rebuild
together. The incumbent TUI consumes bounded records and truthfully leaves the
full picker/manager presentation to this redesign.

- `Query::Hotlist` pages saved order; `Favorite` reads one stable ID.
  `FolderSearch` searches/ranks the full cached collection before paging, with
  All/Favorites/Recent/Open tabs filters, 50 default/200 maximum rows, typed
  targets/availability and source/tab identities. Empty All preserves saved order
  plus up to five deduplicated recents. Quick-key IDs and picker action bindings
  remain core-owned; highlighting/search never probes directories or connects.
- `FolderContext` captures invoking/opposite pane, tab and route generations.
  `folders.open` supports captured current/new/other/other-new and exact existing
  tab switching. `FolderOpen` observations distinguish accepted intent from
  eventual listing, failure and cancellation. Cancel only the addressed intent.
  Other-pane navigation preserves source focus/selection; stale or repeated
  activation cannot replace a newer route or create duplicate destination tabs.
- `folders.resolve` is pick-only and changes no workspace/connection state.
  `folders.complete` does asynchronous bounded local-parent completion; obsolete
  generations cannot publish. Remote typing uses cached known targets without
  authentication. Recents are at most 200 session visits, separate from favorites
  and navigation history, with typed recording/clear controls.
- V2 favorites retain stable record IDs and exact local path components, or
  saved-connection ID plus provider-relative folder, without credentials or
  transient mount identity. Duplicate labels are valid. Forgotten connections
  leave repairable references. Shared sign-in/trust/recovery preserves deep-folder
  intent; connection and favorite partial-save results remain distinct.
- Separate management uses revision-checked Save/edit/remove/reorder/groups/Undo,
  bounded mutation acknowledgements and dirty-draft preservation. Child group
  drafts retain their own reviewed revision. Malformed stores are diagnostics,
  not empty collections to overwrite. Metadata removal/Undo never deletes target
  files. Encoded remote displays preserve typed-target roundtrip identity.

The exact screen-to-field/command mapping belongs to task 1.2; this task does
not introduce an alternative store, ranking rule, engine or API shape.

## Verification and evidence limits

Executed `openspec status --change workspace-tui-redesign --json` successfully
(exit 0): proposal, design, specs and tasks planning artifacts are complete.
Its `isComplete` flag describes artifact readiness, not implemented task status.
Archive/task and ancestry checks above passed, and typed names were checked in
[`lib.rs`](../../../crates/helm-api/src/lib.rs),
[`favorites.rs`](../../../crates/helm-api/src/favorites.rs) and `routes.rs`
against the main specs and existing TUI call sites.

Baseline predicate corrections and their actual captured outcomes are recorded
only in [confirmed-baseline.md](../../../.forge/tui-preflight/confirmed-baseline.md):
the archived Search selection predicate and post-disconnect Connections marker
predicate require adaptation to current contracts. That reference supplies the
reason; this reconciliation does not claim a new PTY run or new e2e proof.

No TDD cycle applies: this task adds a reconciliation document and changes no
product behavior, production code or tests. No new runtime owner is introduced;
core/ops/API retain the observed contracts and `helm-tui` remains their terminal
consumer. CLI, desktop and terminal shared consumers were checked through their
authoritative API/spec handoffs; no consumer was changed in this task. Task
checkboxes, product-loop artifacts and commits remain coordinator-owned.
