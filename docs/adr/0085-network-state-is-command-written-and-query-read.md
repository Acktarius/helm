# 0085. Network state is command-written and query-read

- **Status**: Accepted
- **Date**: 2026-08-30
- **Area**: platform drives / core locations and discovery / frontend API
- **Related**: openspec/changes/archive/2026-08-30-networking-visible-discovery/,
  ADR-0039, ADR-0056, ADR-0076, ADR-0077, ADR-0086

## Context

LAN discovery and native drive inspection can both wait on network or filesystem
work. Helm still needs their results in bounded frontend queries: discovery must
remain observable after a command returns, and mounted network rows must say when
cached inspection proved them inaccessible. Performing either probe from a query
would make routine reads unexpectedly slow and could block pane or overlay chrome.

Core command handlers also conventionally return no product payload. A durable
workspace snapshot is therefore needed between the command that does work and the
query that presents it.

## Decision

Treat network discovery and drive availability as command-owned cached state.
Potentially blocking work runs only through an explicit command or lifecycle owner:
`locations.discover` replaces a bounded workspace discovery snapshot, while
`locations.list` and desktop startup hydration publish the shared drive snapshot.

`Query::DiscoveredLocations`, `Query::Locations`, and pane-chrome queries read only
those snapshots and perform no socket, filesystem, capacity, or reachability probe.
Discovery candidates remain separate from registered Locations, successful
candidates coexist with bounded typed partial errors, and a deterministically
inaccessible network mount remains in the drive snapshot with an unavailable fact.

Every frontend caller that needs mounted rows on first render must await a drive-cache
hydration owner before its first Locations query. The desktop and TUI then publish
mounted/saved rows before starting the separate one-shot discovery phase.

## Alternatives considered

- **Browse or probe inside a query** — rejected because reads would hide mutation,
  repeat expensive work, and could block on dead network resources.
- **Return discovery candidates directly from the command** — rejected because it
  breaks the shared command/query convention and leaves later consumers no stable
  source of truth.
- **Drop inaccessible network mounts** — rejected because disappearance is less
  truthful and less actionable than retaining the row with cached Unavailable state.
- **Continuously monitor discovery and reachability** — rejected for this slice;
  ADR-0086 later assigns continuous discovery, but not reachability monitoring, to
  a bounded workspace-owned lifecycle.
- **Register discovered services as Locations automatically** — rejected because an
  advertisement is not a browsable root and may still require credentials or an OS
  mount.

## Consequences

### Positive

- Frontend queries are deterministic, bounded, and free of network/storage I/O.
- Command → cache → query works over the same transport-neutral API in every frontend.
- Partial browse failures and unavailable mounted shares remain visible without
  discarding successful siblings.
- Fake probes can prove the complete product loop without live multicast or mounts.

### Negative

- Cached answers can be stale until an explicit lifecycle owner refreshes them.
- A caller that forgets hydration can observe an honestly empty cold cache, so first
  render ordering needs regression coverage.
- A synchronous one-shot discovery command may hold its command path until the bounded
  timeout expires.

### Neutral

- Discovery still does not mount SMB or save/connect SFTP automatically.
- This decision did not introduce continuous discovery; ADR-0086 later does so
  without changing this ADR's cached-query rule. Latency status and session reconnect
  policy remain out of scope.

## References

- Archive: openspec/changes/archive/2026-08-30-networking-visible-discovery/
- Discovery contract: openspec/specs/mdns-discovery/spec.md
- Locations contract: openspec/specs/locations/spec.md
- Platform drive contract: openspec/specs/platform-drives/spec.md
- Frontend API contract: openspec/specs/frontend-api/spec.md
