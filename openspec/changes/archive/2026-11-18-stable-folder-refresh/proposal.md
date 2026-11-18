## Why

Manual refresh replaces a settled listing with an empty streaming session. On the audited Windows directory, file rows appear at 43ms but folders arrive only around 507ms and entry 128,000 on a warm cache; the user reports 2-3 seconds. Refresh should keep known folders visible while storage is read again.

## What Changes

- Transfer the existing core listing into the replacement refresh session without copying the full table under the workspace lock.
- Accumulate the replacement read off the visible view and reconcile it once complete; retain cached rows on read failure.
- Keep normal first navigation streaming, deadline/cancellation behavior, new source identity and existing refresh selection/cursor invalidation.
- Defer watch application until the replacement snapshot is settled, then drain queued events normally.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `listing-engine`: cached rows remain queryable during explicit same-folder refresh.
- `workspace-session`: manual refresh keeps the prior listing visible while preserving context invalidation and history semantics.

## Impact

Core listing/session and workspace opening paths, regression tests, headless CLI verification and scoped documentation. No API fields, frontend logic, dependency or provider enumeration changes. First navigation into an uncached folder remains a streaming read.

## Decision record

This change is recorded as [ADR-0143](../../../../docs/adr/0143-manual-refresh-keeps-cache-under-a-fresh-source.md): retain known core rows during refresh while retiring the previous source's action authority.
