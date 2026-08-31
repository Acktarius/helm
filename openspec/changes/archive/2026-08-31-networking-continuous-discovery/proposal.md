## Why

The desktop Locations menu performs one bounded browse only when it opens, so a
NAS that wakes or joins the LAN moments later stays invisible until the user
closes and reopens the menu. Now that discovery has a real desktop consumer,
Helm needs a bounded lifecycle owner and a recoverable change event.

## What Changes

- Add an opt-in, workspace-owned continuous discovery worker that repeats the
  existing one-shot platform probe with bounded timing and clean shutdown.
- Keep the newest bounded candidate/error snapshot queryable and emit a
  debounced `LocationsChanged` invalidation only when that snapshot changes.
- Start the worker in the desktop shell after probe injection; make the open
  Locations menu re-query live candidates on invalidation instead of launching
  its own synchronous browse.
- Extend deterministic fake discovery and the desktop networking product loop
  to prove late service arrival without LAN sockets.
- Keep `helm-cli discover` one-shot and preserve the rule that candidates are
  not registered Locations.
- Supersede only ADR-0039's deferred continuous-browse decision with a new ADR.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mdns-discovery`: add an opt-in continuous lifecycle over the unchanged
  bounded one-shot probe, with bounded state and debounced change notification.
- `frontend-api`: add a transport-neutral, invalidation-shaped
  `LocationsChanged` event recoverable through `Query::DiscoveredLocations`.
- `desktop-overlays`: keep the Locations menu live from cached discovery events and
  remove menu-owned synchronous browsing.
- `shell-acceptance`: prove late fake discovery through the desktop worker,
  cache, event bridge, query, and rendered menu.

## Impact

This touches `helm-platform` fake discovery support, `helm-core` workspace
lifecycle/cache/event fan-out, the `helm-api` schema and generated TypeScript,
the desktop Rust event pump and SolidJS Locations flow, networking acceptance
fixtures, focused docs, and ADRs. It adds no dependency, persisted-data change,
provider, service type, or mount behavior.

## Decision record

This change is recorded as ADR-0086
(`docs/adr/0086-continuous-network-discovery-is-workspace-owned.md`).
