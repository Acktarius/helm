# Design: f77-watch-retention-bounded

## Context

Full-profile soak measured linear per-event memory retention in the watch pipeline
(F77: ~343B/event, 915MB/5min at 8.9k ev/s, bounded churn set). Bounds already
established by prior diagnosis: watcher fds/threads bounded; listing row count
bounded (310 max); debounce batch flushes at least every 400ms (F73's
`WATCH_MAX_BATCH_AGE`). The retention is downstream of event delivery, in
per-event bookkeeping. Recent changes (`fix-stale-entry-id-targets`,
`single-lock-view-id-resolution`) added superseded-EntryId/epoch tracking so stale
ids are refused rather than mis-targeted — a ledger that plausibly grows per
create/delete/rename event if nothing retires entries. Full design rationale in
the Forge session (`.forge/sessions/20260808T111914Z-f77-watch-pipeline-retention-1340df/brainstorm/`).

## Goals / Non-Goals

**Goals:**
- Name the retaining structure(s) with measured evidence before fixing anything.
- Bound the structure by live state without weakening EntryId-stability or
  cursor contracts.
- Turn the full-profile watch-storm gate green at the unchanged 128MiB budget.

**Non-Goals:**
- Budget recalibration (ADR-0064 forbids calibrating onto a defect).
- Watch architecture redesign / notify replacement.
- F75 (copy throughput) — separate change.

## Decisions

1. **Diagnosis-first, fix second.** One task exposes candidate-structure sizes
   (dev/test-only accessors: table id maps, superseded-id ledger, patch buffers,
   channel depth) and drives the existing soak micro-storm to produce per-structure
   growth curves. The fix task takes the named structure as input. Rejected: fixing
   the likeliest suspect blind — a wrong guess ships a useless bound and leaves the
   gate red.
2. **Bound by liveness, not by count.** The fix retires entries no live view,
   query, or persisted cursor can reference (expected: epoch-based retirement of
   superseded EntryIds). A hard LRU/size cap is the fallback ONLY if referenced
   lifetime cannot be tracked precisely — and then the cap must be provably above
   any reachable live set, with the stale-id refusal semantics preserved for
   everything pruned (a pruned id must still be refused, not recycled into a
   different entry).
3. **Zero-cost instrumentation.** Size accessors are `#[cfg(test)]`/dev-feature
   gated; nothing ships on the production path. If a heap profiler shortcut is
   used during diagnosis (dhat-rs behind a feature), it does not land on default
   builds.
4. **The gate defines done.** Acceptance is a green
   `soak watch-storm --profile full --check` on the calibration host (128MiB
   budget unchanged), recorded in `docs/soak.md` with the run's JSONL, plus F77
   resolved in the findings ledger.

## Risks / Trade-offs

- [Retention spread over several small sites rather than one] → the diagnosis
  harness measures all candidates at once; fix tasks repeat per named site (the
  tasks file allows a second fix iteration without re-planning).
- [Retiring superseded ids breaks stale-id refusal] → refusal semantics must be
  preserved for pruned ids (refuse-by-absence with the same typed error, never
  id reuse); the existing stale-entry-id test suites are the regression net.
- [Fix helps but full profile still exceeds 128MiB] → then remaining growth gets
  its own diagnosis round with the same harness; the budget still does not move
  (ADR-0064). The tasks file structures this as an explicit loop.
- [Cursor/session-persist holds references longer than expected] → liveness
  tracking must include persisted cursors (`restore-rebind-only-at-saved-path`
  semantics); the session-restore suites are in the regression net.

## Migration Plan

Purely internal; no wire or storage format changes expected. If retirement
requires a session-file field, it follows the session-store versioning rules and
gets its own spec delta at plan-revision time (explicitly not anticipated).

## Open Questions

None blocking — the diagnosis task's output (the named structure and its numbers)
is the input to the fix task, by design rather than as an unknown.

## Diagnosis outcome (2026-08-08)

Named retainer: **`WatchStream`'s unbounded `mpsc` channel**
(`watch_channel_peak` ≈ 1.83 events/driven-op at 100k; table / pending /
folded flat). There was **no** growing superseded-`EntryId` ledger. Fix used
design decision 2's **provably-safe cap** fallback: `sync_channel(4096)` +
overflow → synthetic `Rescan`. Full soak green at 1.81 MB RSS growth.
