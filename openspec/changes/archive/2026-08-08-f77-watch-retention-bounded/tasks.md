# Tasks: f77-watch-retention-bounded

## 1. Diagnosis

- [x] 1.1 Add dev/test-only size accessors for the candidate structures (listing-table EntryId bookkeeping incl. the superseded-id ledger, patch buffers, watch channel depth) — zero-cost in production builds
- [x] 1.2 Build the diagnosis harness: drive the soak watch-storm micro knobs (or an equivalent in-process micro storm under TestClock) while sampling every accessor; produce per-structure growth curves over cumulative events
- [x] 1.3 Name the retaining structure(s) with measured numbers (bytes/event per structure); record the curves in the session and pick the fix mechanism (epoch-based retirement vs provably-safe cap) per design decision 2
  - **Named:** unbounded `WatchStream` mpsc (`watch_channel_peak` ≈ 1.83 events/driven-op at 100k; table/pending/folded flat). **Mechanism:** bounded `sync_channel` + overflow → synthetic `Rescan` (not an EntryId ledger).

## 2. Fix

- [x] 2.1 Red test first: N churn events over a bounded entry set → the named structure's size is bounded by live state, not N (must fail against current code for the measured reason)
- [x] 2.2 Implement the bound/retirement in the shared runtime path, preserving stale-id refusal (refuse-by-absence, same typed error, no id reuse) and cursor-follow semantics; run the stale-entry-id, cursor, and session-restore suites as the regression net
- [x] 2.3 Re-run the diagnosis harness: the fixed structure's curve is flat post-warm-up; if remaining growth still projects over the full-profile budget, loop: name the next structure (1.3) and fix it (2.1-2.2) — budget never moves (ADR-0064)
  - Post-fix 100k: `watch_channel_peak` caps near **WATCH_CHANNEL_CAPACITY** (4096; diag peak may read CAP+1 from counter race) (was ~183k); table still flat. No second structure needed.

## 3. Gate and closure

- [x] 3.1 `soak watch-storm --profile smoke --check` stays green; `--profile full --check` goes green on the calibration host at the unchanged 128MiB budget (this is the acceptance)
  - Full: RSS growth **1.81 MB** / 128 MiB; smoke: **0.84 MB** / 96 MB.
- [x] 3.2 Update `docs/soak.md` calibration section with the green full-profile watch-storm entry (JSONL evidence in session); resolve finding F77 with the named root cause
- [x] 3.3 Spine + product loop: spine.json row for the boundedness mechanism (runtime owner: the watch worker/table every consumer runs); e2e.json step running the micro boundedness proof through the real binary; `forge e2e run` green
