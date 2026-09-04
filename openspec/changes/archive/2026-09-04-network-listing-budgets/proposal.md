## Why

Every directory listing in Helm fails if no entries arrive within 200 ms. That
budget is `ListingDeadlinePolicy::default()` (`crates/helm-core/src/listing_deadline.rs:26`),
and every production navigation uses it — `open_session` always calls
`ListingSession::open_with_watch`, which takes the default
(`crates/helm-core/src/workspace/mod.rs:165`). No call site outside tests passes
anything else.

A GVfs SMB share enumerates through the local provider over a FUSE mount, so its
first `readdir` crosses the LAN. 300 ms–2 s is normal and effectively guaranteed
on a cold share, so mounted shares routinely show `listing timed out before
enumeration finished` and zero rows, with no retry offered. Two further defects
share the cause: a slow but **empty** directory never lands a batch and is
reported as a timeout instead of "This folder is empty", and the budgets are
inverted — the generous 30 s deadline only applies *after* the first batch lands,
guarding the case that already works.

## What Changes

- **BREAKING (wire):** `EnumerationPhase` gains `Stalled` and `Cancelled`.
  Consumers that match exhaustively need new arms.
- Listing budgets become provider-aware. Network-backed paths get seconds where
  local paths get milliseconds, classified from the cached Location registry so
  GVfs/CIFS shares — which look `Local` to the VFS — are recognised.
- **Slowness no longer fails a listing.** The first-batch failure deadline is
  removed. Only a provider error fails a pane.
- A small working indicator is centred in the affected file-list viewport for
  the full unfinished listing lifecycle; at 1 s (local) / 5 s (network) the
  pane escalates and offers **Cancel**.
- `ListingSession` gains an explicit cancel, reachable from the UI through a new
  `Command::CancelListing`. Rows already landed survive a cancel.
- The 30 s hard abort stops applying to directory listings, so large listings
  over slow links are no longer silently truncated. Find keeps its own
  no-progress deadline unchanged.
- Failed panes gain **Retry**. Cancelled panes keep their path and partial rows
  and offer **Retry** plus **Back** to the previous directory when available.

## Capabilities

### New Capabilities
<!-- none: this change re-cuts existing listing behaviour rather than introducing a new capability -->

### Modified Capabilities
- `listing-deadlines`: thresholds are re-cut around an indicator and an
  escalation point rather than a failure point; the first-batch timeout
  requirement is removed; budgets become provider-aware.
- `listing-engine`: streaming sessions gain an explicit caller-driven cancel
  that preserves already-landed rows.
- `frontend-api`: the observable enumeration phase set widens to include stalled
  and cancelled; a typed `Command::CancelListing` is exposed.
- `file-panel`: panel presentation gains stalled and cancelled states, a visible
  working indicator, a cancel control, and retry on failure.
- `fault-injection`: the list-latency fault becomes reachable from the desktop
  binary under the `e2e-testing` feature so the product loop can drive a real
  stalled listing; its scenarios stop referencing the removed first-batch
  timeout.

## Impact

**Code**

- `crates/helm-core/src/listing_deadline.rs` — policy fields re-cut, phase enum widened
- `crates/helm-core/src/session.rs` — `apply_deadlines`, `batch_loop`, new `cancel_enumeration`
- `crates/helm-core/src/workspace/{mod,navigation,lifecycle,session_persist}.rs` — thread
  cached Locations into the 8 `open_session` / `open_resolved_session` call sites
- `crates/helm-core/src/{dispatch,listing}.rs` — new command variant, phase mapping
- `crates/helm-core/src/find/engine.rs` — pin find's existing slow threshold so its
  behaviour does not move with the listing default
- `crates/helm-api/src/lib.rs` — wire enum, command variant, schema snapshot
- `apps/helm-tui/src/search.rs` — exhaustive match arms for the widened enum
- `apps/helm-cli/src/lib.rs` — phase reporting
- `apps/helm-desktop/frontend/src/panel/{panelState,FilePanel}.tsx|ts` and
  `generated/api.ts` — new states, indicator, cancel, retry

**Contracts**

The public API schema snapshot changes. Every in-repo consumer is listed above;
no external consumers exist.

**Not affected**

The command registry and its keymap snapshot: cancel ships as a mutation variant
(the `SetFilter` precedent), not an `Execute` id, so no binding is added.

## Decision record

This change is recorded as ADR-0093
(`docs/adr/0093-listing-slowness-is-state-not-failure.md`).
