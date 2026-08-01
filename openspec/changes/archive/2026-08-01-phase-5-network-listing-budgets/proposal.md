## Why

Tier 1 Locations can open OS network mounts, but `ListingSession::open` still calls `provider.list` synchronously and the worker has no first-batch / hard deadlines. A hung NFS/SMB mount freezes navigation and can stall the UI thread’s open path — violating Phase 5’s “network is hostile; UI never hostage” rule and the MVP 50 ms / 200 ms listing affordances.

## What Changes

- Listing-session **policy timers** (injected clock): slow signal, first-batch deadline, hard abort.
- Move or wrap the initial `provider.list` so open does not block indefinitely on a hung provider.
- Observability: enumeration phase (Streaming / Slow / Complete / Failed) and/or events; typed timeout errors.
- Keep `query_window` non-blocking; prove with FakeVfs list delay + stepped clock (not wall-clock CI).
- Docs: MVP-PLAN / running-helm note on slow-mount behavior.

**Not in this change:** SFTP/SMB client, mDNS, keychain, wall-clock CI budget gates, polished desktop spinner chrome.

## Capabilities

### New Capabilities

- `listing-deadlines`: session policy timers, slow/timeout phases, fail-closed abort, clock-based tests.

### Modified Capabilities

- `listing-engine`: streaming sessions gain deadline/slow behavior; open must not block forever on `list`.
- `frontend-api`: expose phase and/or slow/timeout events/errors for remote frontends.
- `fault-injection`: FakeVfs list delay/hang sufficient to exercise deadlines (extend if missing).

## Impact

- **Crates:** `helm-core` (session worker), `helm-api`, `helm-testkit`; possibly `helm-cli` e2e.
- **ADR:** likely listing deadline policy + non-blocking open.

## Decision record

- ADR: [`docs/adr/0033-listing-session-deadlines-nonblocking-open.md`](../../../../docs/adr/0033-listing-session-deadlines-nonblocking-open.md)
