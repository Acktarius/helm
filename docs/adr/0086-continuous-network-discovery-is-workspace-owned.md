# 0086. Continuous network discovery is workspace-owned

- **Status**: Accepted — **protocol set and production default extended by
  ADR-0089**
- **Date**: 2026-08-31
- **Area**: helm-core / desktop lifecycle / frontend API / mDNS discovery
- **Related**: openspec/changes/archive/2026-08-31-networking-continuous-discovery/, ADR-0039,
  ADR-0085, ADR-0020, ADR-0089

## Context

The desktop Locations menu currently starts one bounded discovery browse when it
opens. A service that appears later remains invisible until the menu is reopened.
ADR-0039 deferred continuous browse, and ADR-0085 rejected continuous monitoring
only for its earlier one-shot slice. Neither decision assigned a lifecycle owner
for keeping the cached discovery snapshot current.

Queries must remain bounded reads, and discovery candidates must remain separate
from registered Locations. The CLI also needs to retain its finite one-shot
behavior for scripts and headless use.

## Decision

After injecting its discovery probe, the desktop explicitly starts one opt-in,
workspace-owned discovery worker. `helm-cli discover` does not start that worker;
it continues to perform one bounded browse and exit.

The worker repeatedly calls the unchanged bounded
`DiscoveryProbe::browse(timeout)`. It shares only the bounded, normalized cached
snapshot of candidates and typed partial errors. Queries never browse the network.
When a normalized snapshot differs from the previous snapshot, the workspace
replaces the cache, increments its monotonic generation, and emits a debounced
`LocationsChanged { generation }` event through the existing event bus. Equal
snapshots neither increment the generation nor emit an event.

The event is an invalidation notice, not a data stream: it contains no candidate
or error data. A consumer that misses one or more events recovers the newest
complete snapshot through `Query::DiscoveredLocations`.

At most one continuous worker runs per workspace. Dropping the workspace signals
the worker to stop. A bounded browse already in flight may finish, so shutdown can
take up to that browse's timeout, but the worker starts no later browse.

Discovery remains advisory. It never registers, mounts, authenticates, or saves a
Location. This decision supersedes only ADR-0039's continuous-browse deferral and
ADR-0085's rejection of continuous monitoring for its prior slice. Their platform
probe, candidate-not-Location, cached-state, and query-read rules remain in force.

## Alternatives considered

- **Let the Locations menu own polling** — rejected because discovery would stop
  when the menu closes, each menu instance could create another poller, and UI
  lifetime would own network work that other consumers also need.
- **Add a streaming platform discovery trait** — rejected because the existing
  bounded `DiscoveryProbe::browse(timeout)` already contains platform and fake
  implementations. A second trait would duplicate cancellation, error, fixture,
  and platform behavior without changing what the workspace needs.
- **Keep explicit one-shot refresh only** — rejected for the desktop because late
  arrivals and removals would still require reopening the menu. It remains the CLI
  behavior.

## Consequences

### Positive

- An open desktop Locations menu can recover late arrivals, changes, and removals
  through one workspace cache and the existing event bus.
- Queries remain bounded and perform no network I/O.
- Missed or coalesced events do not lose state because consumers re-query the full
  current snapshot.
- Fake probes can test the same repeated-browse lifecycle without LAN traffic.

### Negative

- Every desktop workspace produces periodic background multicast traffic while
  continuous discovery is active.
- Workspace shutdown may wait for at most one bounded in-flight browse to finish.
- Cached results can remain stale until the next browse, and debouncing delays
  notification by its bounded window.

### Neutral

- ADR-0089 later extends the protocol set and production default without changing
  this workspace lifecycle. Battery-aware pausing, assisted mounting, and
  auto-reconnect remain out of scope.
- Discovery still does not turn a candidate into a registered Location or perform
  any mount, authentication, connection-save, or reconnect action.

## References

- Archive: `openspec/changes/archive/2026-08-31-networking-continuous-discovery/`
- Discovery specification: `openspec/specs/mdns-discovery/spec.md`
- Event specification: `openspec/specs/frontend-api/spec.md`
- Desktop specification: `openspec/specs/desktop-overlays/spec.md`
