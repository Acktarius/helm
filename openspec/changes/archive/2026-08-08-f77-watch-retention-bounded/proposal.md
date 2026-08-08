# Proposal: f77-watch-retention-bounded

## Why

The soak release gate's full-profile watch-storm FAILs on finding F77: sustained
event traffic retains ~343 bytes per event linearly (measured 915MB over a 5-minute
storm at 8.9k events/s against a 128MiB budget, on a bounded 200-file churn set
whose listing never exceeded 310 entries). A day of real NAS/watch activity leaks
the same way. The MVP release is mechanically blocked on this gate (ADR-0063), and
ADR-0064 forbids recalibrating the budget onto the defect.

## What Changes

- A dev-only diagnosis pass names the retaining structure(s): test/feature-gated
  size accessors over the candidate sites (listing-table EntryId bookkeeping /
  superseded-id ledger, patch buffers, watch channel depth) driven by the existing
  soak micro-storm knobs, producing measured growth curves per structure.
- The named structure gains a correctness-preserving bound or garbage collection
  (expected shape: epoch-based retirement of superseded EntryIds no live view can
  reference), in the shared runtime path every consumer runs.
- A red/green boundedness test: N churn events over a bounded entry set leave the
  structure sized by live state, not by N; all EntryId-stability and cursor
  contracts stay green.
- The full-profile watch-storm gate goes green on the calibration host; the soak
  evidence and `docs/soak.md` calibration entry are updated; finding F77 resolved.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `listing-engine`: the "Watch-driven in-place patching" requirement gains a
  boundedness clause — memory attributable to watch-driven patching SHALL be
  bounded by live listing state, not by cumulative event count.

## Impact

- `crates/helm-core` (listing table / session watch path — exact site named by the
  diagnosis task; suspected: superseded-EntryId ledger from the stale-id work).
- `crates/helm-cli` soak watch-storm: no behavior change; its full profile becomes
  the acceptance gate.
- `docs/soak.md` calibration entry; `.forge` finding F77 resolution.
- No wire API changes; no frontend changes.


## Decision record

No ADR — non-architectural change (defect fix: bound an unbounded channel; overflow reuses existing Rescan recovery). Budget policy already ADR-0064.
