## Why

Network exploration is squeezed into the Locations switcher, where servers, shares, saved shortcuts and mounts look duplicated. Users need a compact way to jump to known places and a normal pane-sized view for discovering and browsing servers.

## What Changes

- Add a bounded core network catalogue and typed Network/Server pane routes with stable endpoint rows, explicit capabilities and route-aware command availability.
- Replace the overloaded chooser with This device / Saved / Other connected plus Browse network, Connect to server and Manage saved.
- Add Saved & connected / Nearby views, compact share rows, row menus, truthful empty/partial/stale discovery and manual share entry.
- Preserve existing setup and connection commands as the interim handoff; protect invoking tab identity during asynchronous share browse/open.
- **BREAKING (store format):** write versioned typed session routes, migrate legacy sessions, and keep file cursor/selection/history semantics; no remote-recovery behavior change in this slice.
- Prove N01–N05, N17, N19 and N22 through core/CLI fixtures and the existing native desktop harness.

## Capabilities

### New Capabilities

- `network-browser`: Bounded catalogue, navigation surfaces, capability-aware actions and discovery presentation.

### Modified Capabilities

- `workspace-session`: Typed routes, route history and preserved independent file-tab state.
- `session-store`: Versioned route persistence and legacy migration.
- `network-share-controls`: Pane-based share browsing with exact mount selection and preserved recovery affordances.
- `frontend-api`: Bounded catalogue and route contracts, compatibility and snapshots.
- `helm-cli-ls`: Headless catalogue/route actions and distinct-share product proof.
- `desktop-playwright`: Native browser/switcher state acceptance.

## Impact

Touches core locations/workspace/session, platform discovery observation, API/generated bindings, CLI, desktop locations/panes and exhaustive TUI consumers. No new provider or dependency; SMB remains OS-assisted and SFTP native.

Depends on workspace-shell-redesign and workspace-operations-redesign completing and syncing. It is order 6 in the [delivery plan](../../../../design/workspace-refresh/PLAN.md), followed by [connection setup](../2026-09-14-workspace-network-connections/proposal.md) then [recovery](../../workspace-network-recovery/proposal.md). Read the [network design](../../../../design/workspace-refresh/NETWORKING.md), [22-state walkthrough](../../../../design/workspace-refresh/NETWORK-MOCKUPS.md) and [visual contract](../../../../design/workspace-refresh/VISUAL-CONTRACT.md). Images remain proposed references, with their enumerated corrections; artifact readiness is not implementation completion or exact-image approval.

## Non-goals

Unified connection editor, saved-record migration, new connection-attempt lifecycle, retained unavailable remote tabs, new protocols or native SMB replacement. Those lifecycle changes belong to the next two slices, not optional omissions from the overall redesign.

## Decision record

This change is recorded as ADR-0112 (docs/adr/0112-typed-pane-routes-and-session-v2.md).
