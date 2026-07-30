## Context

Phase 3A-ii delivered a crash-safe operation engine, a transport-neutral job surface, and
headless proof through `helm-cli`. The desktop still rejects every file and job command. That
guard is intentional: starting filesystem work without showing progress or a parked conflict
would make an active operation indistinguishable from a finished one.

Phase 3B supplies the missing desktop surfaces while preserving the existing architecture.
`helm-ops` remains workspace-blind, conflicts remain queryable data resolved by commands, and
item boundaries remain the durable checkpoint. The Tauri shell owns the long-lived core session
and journal attachment; Solid owns presentation and transient interaction state.

## Goals / Non-Goals

**Goals:**

- Attach the desktop's operation engine to a durable queue directory during shell startup.
- Let F5, F6, Shift+Delete, F7, and Shift+F6 reach the operation engine through the existing
  command and query boundary.
- Keep queue progress, controls, failures, and parked conflicts visible and recoverable by
  re-querying after invalidation events.
- Reopen abandoned jobs after restart without automatically resuming filesystem writes.
- Make recovered-job resume a first-class transport-neutral command shared by desktop and CLI.
- Prompt for the only operation inputs the desktop does not already have: mkdir and rename names.

**Non-Goals:**

- Trash, an F8 binding, or a `Delete` binding. Permanent delete remains Shift+Delete.
- Shift+F4 new-file creation.
- A core aggregate-progress query, chunk-level resume, provider fast paths, or engine concurrency
  greater than one.
- Phase 2B-ii polish, `helm-tui`, or soft refusal of DOS and trailing-dot names under `\\?\`.

## Decisions

### 1. Keep the shell thin and let Solid own queue chrome

Rust resolves the queue directory, opens and attaches the engine, and forwards the existing job
wire. Solid renders the progress strip, expandable job panel, conflict card, and name prompts.
The bridge gains no queue view-model and no product-specific conflict callback.

*Alternative — a core-owned queue view-model:* rejected because the existing bounded job queries
already contain the required facts. A second API would duplicate presentation policy before any
other frontend has demonstrated a shared need.

*Alternative — a modal-only operation UI:* rejected because recovered and dismissed parked jobs
need a persistent home. A modal cannot represent show-and-wait recovery without blocking startup.

### 2. Resolve the journal directory at the desktop boundary

By default the shell uses Helm's platform data directory with a `queue` child (for example
`~/.local/share/helm/queue` on Linux). `HELM_QUEUE_DIR` overrides the complete queue directory for
tests and machine-local configuration. The engine continues to accept a path and remains free of
platform-directory policy.

If the directory cannot be resolved or opened, the window still opens and presents an actionable
status error. File and job commands remain unavailable because no engine is attached.

*Alternative — choose a path inside `helm-ops`:* rejected because storage location is frontend
and platform policy, not operation-engine correctness.

*Alternative — require a configured path:* rejected because a desktop application must have a
safe durable default; the environment override remains available for operators and tests.

### 3. Recover by showing abandoned jobs and waiting

Opening an existing journal reconstructs abandoned and parked jobs for the panel, but performs no
filesystem work. The user explicitly resumes an abandoned job. Parked conflicts remain parked and
are resolved through their existing command.

*Alternative — auto-resume on startup:* rejected because opening Helm would immediately restart
writes before the user can inspect their scope or destination.

*Alternative — discard abandoned jobs:* rejected because it loses durable intent and makes
completed checkpoints inaccessible to the user.

### 4. Add `ResumeRecovered` as a first-class command

Recovered jobs have a distinct resume transition. `Command::ResumeRecovered` carries an opaque job
identifier, is registered under a stable command id, is snapshot-guarded, and is used by both
desktop and `helm-cli queue recover --resume`. This closes the current CLI-only direct-engine
escape hatch.

*Alternative — special-case recovery in the Tauri bridge:* rejected because it would be
in-process-only and violate the transport-neutral API boundary.

*Alternative — overload ordinary `ResumeJob`:* rejected because paused live work and abandoned
recovered work have different preconditions; retaining the distinction makes invalid transitions
typed and testable.

### 5. Compute aggregate progress in Solid

The progress strip queries the bounded job summaries and sums known item and byte totals
client-side. Active jobs contribute to the aggregate; terminal jobs do not. If every active job
has a known byte total, the strip uses bytes; otherwise it uses item counts and preserves an
indeterminate state when no meaningful denominator exists.

`JobUpdated` invalidates `Jobs`, the affected `Job`, and its `JobErrors` view. It does not carry
progress content and does not invalidate listings.

*Alternative — add an aggregate query:* deferred because concurrency remains one and the current
job summaries are already required by the panel. A wire addition is justified only if measured
payload or multi-client needs emerge.

### 6. Use a hybrid conflict interaction

When a queried job enters `AwaitingDecision`, Solid auto-opens one focused conflict card. The card
offers Skip, Overwrite, Rename, and Fail plus apply-to-all. Dismissing it sends no decision and
leaves the job parked; the panel remains the source of truth and can reopen it. Additional parked
jobs are badged in the panel.

The desktop submits file operations under `ConflictPolicy::Ask`. The card queries conflict data
and sends `ResolveConflict`; the engine never invokes a frontend callback.

*Alternative — an undismissable modal:* rejected because multiple jobs may park and the user must
remain able to inspect the queue without accidentally choosing a policy.

*Alternative — default overwrite or skip:* rejected because either silently risks data or silently
does less work than requested.

### 7. Prompt for mkdir and rename names before submission

F7 and Shift+F6 open a small Solid prompt. Confirming a valid non-empty name dispatches the
registered file command; Escape or cancel dispatches nothing and creates no job. Copy, move, and
permanent delete require no prompt and dispatch directly.

*Alternative — encode prompting in the command handler:* rejected because prompting is frontend
interaction and cannot cross a transport-neutral command boundary.

*Alternative — defer mkdir and rename:* rejected because the minimal prompt is sufficient to make
the already-implemented commands honestly reachable in this phase.

### 8. Lift `refuse_writes` only after engine attachment

The structural bridge refusal for file and job commands is removed. Dispatch now relies on the
normal typed no-engine error if startup could not attach the queue. The former `no_write_path`
guard is inverted to prove a desktop file command submits a job when attachment succeeds. The
status bar no longer describes Helm as navigator-only.

*Alternative — leave the guard and selectively bypass commands:* rejected because two dispatch
paths would drift and make registry or chord behavior route-dependent.

## Risks / Trade-offs

**A startup path failure could otherwise create a false-ready shell** → the shell remains usable
for navigation but presents a persistent actionable error, and write controls remain unavailable
until an engine exists.

**Client-side aggregation can briefly lag the engine** → `JobUpdated` invalidates rather than
carrying state, so the next query repairs the view even after dropped events. The strip never
claims more precision than job summaries provide.

**A dismissed conflict can look forgotten** → the job stays visibly parked and badged in the
panel, which remains the authoritative route back to every unresolved conflict.

**Recovered jobs can modify stale destinations when resumed** → show-and-wait requires explicit
user action and exposes the job plan before resumption. It does not weaken the engine's repeated
write-time conflict check.

**Environment overrides can split queue history** → `HELM_QUEUE_DIR` intentionally selects the
whole queue location. Documentation and errors report the resolved path so operators can identify
which journal was opened.

**Permanent delete is now reachable while trash is absent** → only the explicit Shift+Delete
binding and permanently named command are exposed. F8 and Delete remain unbound.

## Migration Plan

1. Add the transport-neutral `ResumeRecovered` command, registry entry, generated frontend type,
   schema snapshot update, and route the existing CLI recover-resume flag through it.
2. Add platform data-directory resolution and `HELM_QUEUE_DIR`; attach the engine during
   `ShellState::open`, with a non-fatal actionable startup error on failure.
3. Wire `JobUpdated` to invalidate job queries and add Solid queue state derived from existing
   query results.
4. Land the progress strip and job panel, then recovered-job and ordinary job controls.
5. Land the hybrid conflict card and name prompts; submit desktop file operations with
   `ConflictPolicy::Ask`.
6. Remove `refuse_writes`, invert the desktop write guard, and remove navigator-only status copy
   only after the queue surfaces are present.
7. Prove the product loop: submit a copy, park and resolve a conflict, restart over an abandoned
   journal, observe no auto-resume, then explicitly resume.

Rollback is a code revert. Existing journals remain valid Phase 3A-ii journals; reverting removes
the desktop reader but does not rewrite or discard persisted records.

## Open Questions

- **DEFERRED:** Revisit a core aggregate-progress query when concurrent execution or measured
  job-summary payloads make client aggregation inadequate.
## Context

Phase 3A-ii shipped `helm-ops` (jobs, conflicts-as-data, crash-safe journal) and
proved it through `helm-cli`. The desktop shell still refuses every
`Category::File` command and every job-control command in `bridge::refuse_writes`,
because there is no progress strip, no job panel, and no conflict UI. `ShellState`
never calls `attach_engine`. Solid's event pump already forwards `JobUpdated` from
Rust, but `events.ts` drops anything without an `affectedTab`.

Constraints that do not move:
- ADR-0020 — engine is workspace-blind; one event bus.
- ADR-0021 — checkpoint = item boundary; resume redoes the in-flight item.
- ADR-0022 — conflict parks as data; resolution is a command.
- P2 — every capability remains CLI-drivable; desktop proves wiring + chrome.
- FINDING-7 — `Engine::resume_recovered` has no `Command` today; CLI reaches it
  by a direct call the desktop cannot share.

Stakeholders: desktop users who expect TC F5/F6/F7/Shift+F6/Shift+Delete to work;
operators who crash-restart mid-copy and must not lose work *or* be surprised by
an auto-resume of a multi-GB job.

## Goals / Non-Goals

**Goals:**
- Attach a long-lived engine to the desktop session on a default journal path.
- Ship progress strip + expandable job panel + hybrid conflict card + minimal
  name prompts for mkdir/rename.
- Lift the structural write refusal; file.* chords reach the engine under `Ask`.
- Recover-on-startup = show abandoned jobs; resume only on explicit user action.
- Close FINDING-7 with `Command::ResumeRecovered`.
- Prove the product loop on desktop (copy, conflict resolve, restart show-and-wait).

**Non-Goals:**
- Trash / binding F8 or Delete; Shift+F4; provider fast paths; 2B-ii polish; TUI.
- Core-owned aggregate-progress query; engine concurrency > 1; chunk-level resume.
- Soft refusal of DOS device / trailing-dot names under `\\?\`.

## Decisions

### 1. Thin shell, Solid owns chrome
Rust attaches the engine and forwards the existing job wire. Solid owns strip,
panel, conflict card, and name prompts. **Rejected:** a core “queue view model”
query (premature API for TUI that does not exist yet); modal-only unlock (no
home for show-and-wait abandoned jobs).

### 2. Default journal path
Platform data directory (e.g. Linux `~/.local/share/helm/queue`), with
`HELM_QUEUE_DIR` override for tests and atypical installs. Possibly a small
`helm-platform` helper if none exists; otherwise desktop-local resolution that
documents the same contract. **Rejected:** beside session file only (couples UI
session to crash journal); ephemeral temp (contradicts crash-safety).

### 3. Startup recover = show and wait
`Engine::open` reloads the journal; abandoned jobs appear in the panel; nothing
calls resume until the user does. **Rejected:** auto-resume (surprising
throughput on open); recover-discard-only (throws away redeemable work).

### 4. Hybrid conflict UX
Auto-open a focused card on `AwaitingDecision`; dismiss without deciding leaves
the job parked; panel remains the source of truth for multiple parks.
`ResolveConflict` stays the only resolution path. **Rejected:** blocking modal
stack; panel-only (too easy to miss on F5).

### 5. Aggregate progress is client-side
Sum / derive strip state from `Query::Jobs`. No new aggregate query in 3B.
**Deferred:** a bounded aggregate query if strip cost becomes real.

### 6. `ResumeRecovered` on the wire
New `Command` (+ registry id) wrapping today's engine entry point. CLI
`--resume` should use it. API snapshot bumps. **Rejected:** keeping a
desktop-only bridge escape hatch.

### 7. Name prompts in-shell
Before dispatching `file.mkdir` / `file.rename`, Solid collects a name; Esc
cancels with no command. Copy/move/delete need no prompt.

### 8. Unlock mechanics
Remove `refuse_writes`. Re-anchor `no_write_path.rs` to assert file.* yields a
queued job when the engine is attached (or equivalent positive proof). Statusbar
drops “navigator only”.

## Risks / Trade-offs

- **[Risk] Unreadable / unwritable queue dir at startup** → Mitigation: open the
  shell as a navigator, surface an actionable status error; do not crash the
  window; refuse writes until the engine attaches successfully.
- **[Risk] Client-side aggregate drifts under many jobs** → Mitigation: engine
  concurrency is 1 today; revisit with a query if that changes.
- **[Risk] Conflict card dismissed and forgotten** → Mitigation: panel badge +
  strip indication while any job is `AwaitingDecision`.
- **[Risk] Playwright / acceptance gap for conflict + restart** → Mitigation:
  product-loop task is last implement task; `forge e2e` steps must exercise both.
- **[Trade-off] Solid owns more state** → acceptable under P2; TUI can grow a
  thinner consumer later without blocking unlock.

## Migration Plan

1. Land `ResumeRecovered` + snapshots (CLI can migrate `--resume` in the same
   change).
2. Attach engine + default path + env override; keep refuse until UI mounts, or
   lift refuse in the same commit as strip/panel smoke.
3. Ship strip/panel/card/prompts; lift refuse; flip guards and specs.
4. Desktop acceptance / e2e: F5, conflict resolve, restart show-and-wait.
5. Docs: `running-helm.md`, MVP-PLAN 3B status.

Rollback: revert the change; `refuse_writes` returns; CLI queue path unchanged.

## Open Questions

None blocking. DEFERRED: core aggregate query; soft name refusal under `\\?\`;
trash/F8.
