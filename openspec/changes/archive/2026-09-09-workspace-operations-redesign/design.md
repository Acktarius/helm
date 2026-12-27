## Context

`ActivityRow` distinguishes one job from aggregate progress; `JobPanel` renders the supplied jobs in order with controls below metadata. `JobInfo` exposes state and four counters but no general route, current-file byte progress or timing. `JobUpdated` is an invalidation signal. The engine already owns plans, item execution, failures, journal recovery and progress thresholds.

This change implements [OPERATIONS.md](../../../../design/workspace-refresh/OPERATIONS.md). It follows the shell change and preserves its command gateway, Undo, theme tokens and focus routing. The new images are proposed concepts; original approved shell/settings images remain unchanged. No frontend may infer operation paths from the current panes.

## Goals / Non-Goals

**Goals:** Keep unfinished work reachable before history; give every operation truthful progress and addressed controls; expose inspectable long transfers through the same core/API to desktop and CLI; keep payloads, observation memory and notification work bounded.

**Non-Goals:** New scheduling policies, queue reordering, retry/run-now/global controls, daemon or cross-process live-control service, new settings/dependencies, speed charts, journal execution-policy changes, unrelated shell or pane styling.

## Decisions

### 1. Separate current work from terminal history

Add a bounded queue-view query with Active and History filters, explicit total counts, stable ordering and a separate membership/order generation. Active includes every unfinished job through paging, independently of terminal-history limits. Its priority is awaiting decision, recovered awaiting resume, running, paused, then queued; ties use submission order. History sorts by recorded terminal sequence, newest first; legacy records without a finish timestamp display “Time unavailable”.

An accompanying fixed-size queue summary carries state counts and the featured IDs needed by the closed band, so rendering the band never requires fetching every active page. Ordinary byte updates change job generation, not ordering generation. Page membership changes invalidate the window; clients re-anchor by job ID rather than combining incompatible pages. Reversing the existing recent-N array was rejected because it can still exclude older running jobs and bury errors.

### 2. Add observation contracts without changing existing execution controls

Use additive typed queries for queue windows/summary, one job's transfer details and its file window; add an addressed acknowledgement command for terminal issues. Keep `Jobs`, `Job`, `JobErrors`, pause/resume/cancel/conflict/recovery and Undo shapes available. Concrete Rust variant names are selected alongside the schema tests, with all exhaustive Rust/TypeScript consumers updated together.

Use a maximum of 128 rows per new window; reject oversized requests with typed errors, and allow zero-length count-only queries. Each response supplies job/order generation, total, retained range and explicit unknown/expired/not-found states as appropriate. Never serialize full source sets, plans or recursive file trees. Source/destination summaries are captured with the accepted request, with bounded source counts and one representative path for multi-source work. Redact credentials using existing location identity rules.

### 3. Record current-file facts in the engine's existing execution path

Add a fixed-size observation snapshot: phase, progress basis and known/unknown totals, route summary, optional current item/path and its byte counts, succeeded/skipped/failed/pending counts, monotonic timing and optional rate/estimate. Keep file outcomes separate from plan-item counters because directory steps and skipped/failed items are not copied files. Transfer, preparation and finalization are distinct observation phases, not invented success states or new job-control transitions.

Update current-file byte facts at the existing chunk/segment accounting points, including generic copy, native fast paths and copy-then-delete moves. Cheap rename/trash/delete paths report item/phase progress without invented transfer rates. Preserve threshold/item-based event emission; no timer per job and no event per file-list row. Engine aggregates may remain for existing consumers; the desktop band's displayed percent names one operation.

### 4. Bound file outcomes and state retention explicitly

Reuse existing plan windows for pending entries; retain compact completed-item observations in an engine-owned ring, capped at 1,024 entries per job and 8,192 across the engine, evicting oldest observations first. Current-item state is stored separately and is never evicted while that item runs. A window reports retained ranges, total known outcomes and expired regions; it must not relabel missing observations as Waiting or Success. Do not add a second whole-plan copy to support the UI.

Detailed observation is session data. After restart, recover route/progress/outcomes only where existing request/journal facts prove them; show unavailable detail and timing elsewhere. Keep existing durable failure windows and execution recovery intact. This avoids a new durable per-chunk log and preserves rollback compatibility. Document these limits in the dialog and user guide; they are fixed implementation bounds, not new preferences.

Terminal issue acknowledgement lives with the current engine session and records the observed failure generation/count. Viewing Issues sends acknowledgement for the version actually displayed; later errors remain unreviewed. Acknowledgement never clears failures, removes history or resolves a conflict. On restart, recovered terminal issues may be shown again; state this session boundary rather than invent durable review state.

### 5. Calculate rate from monotonic work samples

Keep a bounded ring of at most 32 byte/time samples over the most recent five seconds of active transfer. Compute rate from byte deltas and monotonic intervals; require at least two samples spanning 250ms before showing a rate. Exclude pause/conflict intervals and reset the sample window on resume, item/provider transition or recovery. ETA is remaining known transfer bytes divided by a fresh rate and is explicitly approximate.

Elapsed time means time since execution started in this process, including user pauses, not time since submission or dialog opening; recovered pre-process elapsed time is unavailable. Expire rate/ETA after five seconds without a fresh transfer sample; never show them while queued, paused, blocked or finalizing. A read can compute freshness using the injected clock without emitting timer-driven progress events. The UI may refresh visible time/freshness at one coalesced cadence; it must not synthesize transferred bytes. Tests use the stepped clock and work counts.

### 6. Build the three UI levels with stable targets

The closed band shows idle, one detailed row, two compact individually actionable rows, or a named featured row plus state counts for three or more. Label its track Overall; never use a blended queue percent. Queue disclosure and Details are separate controls. The drawer opens Active at the top with sticky Active/History tabs, bounded pages, a state count and a roughly 40%-height resizable body that preserves useful file panes. Provide keyboard resizing as well as pointer resizing.

Each row uses fixed Details / Pause-Resume-Review / Cancel slots; a missing action leaves its slot empty. Percentage changes do not reorder rows. Bind actions to the job ID captured at activation; preserve focus/scroll anchors on regrouping and prevent a pointer-down/up spanning a row move from acting on the replacement job. Command pending/refusal state stays beside its addressed row.

Details is immediately available for any retained job. It shows route, overall progress, optional current-file progress, timing and bounded Files/Issues tabs. Closing or Escape does not cancel; terminal transitions leave the dialog open. Preserve existing conflict-card routing and modality so Review never creates two competing focus traps. Unknown totals get indeterminate progress, finalizing is not completion, and terminal errors stay discoverable through an attention link without increasing the unfinished count.

### 7. Refresh authoritative state, scoped to visible detail

Continue to treat events as invalidations. Refresh visible queue windows/summary and the affected job; request current-file detail and file/error windows only for the opened dialog/tab. Coalesce events through existing query scheduling, discard late responses for a closed/replaced dialog, and re-read after reconnects or missed events. Closing Details releases its extra subscriptions/polling; unrelated file listings are not invalidated by job observation alone.

### 8. Prove the same facts through the product entry points

Expose detail/window/acknowledgement through the existing CLI workspace-session grammar for a live in-process job, and retained inspection through one-shot queue commands where supported. A second CLI process cannot observe another process's volatile transfer samples; document unavailable values rather than inventing a service. Update TUI decoding/exhaustive routing and truthful summary fallback; no TUI visual redesign is required.

Use the existing CLI and desktop harnesses with real jobs and controlled FakeVfs work/clock boundaries. Verify destination bytes, final outcomes and cancellation cleanup as well as presentation. Capture the four operation views at 1280×800 and 1024×768 in Daylight/Night, plus other themes, focus, reduced motion and enlarged text. Generated reference mistakes are corrected as enumerated in OPERATIONS.md/PROVENANCE.md, never copied into real progress.

## Risks / Trade-offs

- A legacy partial summary looks precise → separate unavailable/unknown/expired states and route/timing provenance.
- New detail accounting slows copies → constant-size samples/current state, capped outcome rings, existing event thresholds, work-count regression guards and scoped benchmark checks.
- History growth hides or starves active work → separate indexed active/history views and bounded pages, with constant-size band summary.
- Regrouping changes an action target → stable IDs, preserved anchors, pointer-gesture regression and acknowledged command state.
- Multiple parked jobs or completion steals focus → reuse existing conflict coordinator, preserve dialog identity and focus return.
- Old journal cannot reconstruct a file list or timestamps → expose missing observation explicitly; no execution-journal migration just to paint history.
- New contracts collide with the still-active shell change → sequence implementation and sync after shell, then replace its named queue requirement in this delta.

## Migration Plan

1. Finish/sync `workspace-shell-redesign`; reconcile its final queue spec and read its acceptance evidence. Add regressions and settle additive type names before implementation.
2. Implement queue classification and observation contracts with bounded engine state; expose them through core/API/CLI and update generated/exhaustive consumers.
3. Land the adaptive band and Active/History drawer, then the complete details dialog. Partial presentation alone is not completion.
4. Run scoped tests/lints/builds and real product loops, record visual evidence under `design/workspace-refresh/evidence/workspace-operations-redesign/`, update live documentation and make the ADR judgment.
5. Archive only after all tasks and evidence pass. Existing journal execution data remains readable; rolling the frontend back loses new inspection views but does not change accepted jobs or safety controls. Observation rings and acknowledgement can be discarded without rewriting durable history.

## Open Questions

No product-scope decision blocks planning. Implementation must verify all provider paths actually expose byte samples and document their unavailable cases. Exact new API names are a typed-contract task, not an excuse to omit detail. The four new images have proposal-level review only; record the final visual review separately and preserve original approved references. Any genuinely new test infrastructure follows the repository's separate approval rule; do not label an unrun loop as passed.
