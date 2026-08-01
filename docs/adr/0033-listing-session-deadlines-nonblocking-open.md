# 0033. Listing deadlines live on ListingSession; open never waits on list

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-core / helm-api
- **Related**: openspec/changes/archive/2026-08-01-phase-5-network-listing-budgets/, openspec/specs/listing-deadlines/spec.md, ADR-0032

## Context

Phase 5 Tier 1 can open OS network mounts (ADR-0032), but `ListingSession::open`
called `provider.list` on the caller thread and the worker had no slow /
first-batch / hard deadlines. A hung NFS/SMB readdir could freeze navigation
and violate MVP listing affordances (~50 ms slow, ~200 ms first batch).

## Decision

- Enforce a configurable **`ListingDeadlinePolicy`** on **`ListingSession`**
  (provider-agnostic), backed by an injected `Clock`: default slow ≈ 50 ms,
  first-batch ≈ 200 ms, hard abort longer (30 s).
- Run the initial `provider.list` on the **session worker** so `open` returns
  promptly; hangs become Slow then Failed with typed `ListingTimeout`.
- Keep already-landed rows on hard abort; expose phase + error on
  `WindowResult` (`enumeration_phase`, `listing_error`).
- Prove thresholds with TestClock + FakeVfs hang — not wall-clock CI gates.

## Alternatives considered

- **Deadlines only in LocalProvider** — rejected: remotes later must share the same policy.
- **Wall-clock CI asserts for 50/200 ms** — rejected: flaky; budgets stay clock-injected.
- **Fail open sync on list error** — rejected for hangability; Missing path still uses a cheap sync `metadata` probe for navigate fail-closed (hung `stat` remains out of scope).

## Consequences

### Positive
- Hung list cannot stall `ListingSession::open` / mid-hang `query_window`.
- Frontends can show Slow / Failed without blocking I/O.
- Same policy covers OS network mounts and future remote providers.

### Negative
- Navigate still sync-probes `metadata` before swapping a tab (hangable `stat`).
- Phase is queryable on windows; not necessarily pushed on every `ListingUpdated`.

### Neutral
- CLI product loop uses `workspace --hang-list` + `query listing-status` / `exec-nowait`.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-network-listing-budgets/`
- Spec: `openspec/specs/listing-deadlines/spec.md`
