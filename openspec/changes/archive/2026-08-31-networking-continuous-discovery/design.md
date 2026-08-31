## Context

Helm already has a portable, synchronous `DiscoveryProbe::browse(timeout)`, a
bounded workspace discovery cache, `Query::DiscoveredLocations`, and a desktop
Locations menu that runs `locations.discover` once per open. The shared event
bus already transports listing and job invalidations without making events the
only source of product state. ADR-0039 deferred continuous browse when only the
CLI consumed discovery; the desktop menu now makes that limitation visible.

The worker must not hold the desktop's workspace command lock during network
I/O. It must preserve P1's bounds, P2's queryable state, the platform/core
socket boundary, and ADR-0004's rule that missed events recover through a query.

## Goals / Non-Goals

**Goals:**

- Discover late-arriving and disappearing SMB/SFTP advertisements while the
  desktop runs.
- Keep browse duration, refresh frequency, cached records, event rate, and
  shutdown bounded.
- Update the open Locations menu through the existing cache/query boundary.
- Preserve one-shot CLI discovery and deterministic socket-free tests.

**Non-Goals:**

- New DNS-SD service types, WS-Discovery, in-app SMB mounting, remote latency,
  session auto-reconnect, or new settings/UI controls.
- Auto-registering, authenticating, mounting, or saving a discovered service.
- Replacing `DiscoveryProbe` with a streaming protocol-specific interface.

## Decisions

### Repeat the unchanged one-shot probe in an opt-in workspace worker

`Workspace::start_continuous_discovery(options)` starts at most one named
thread. Production desktop options use a bounded browse timeout and refresh
interval; focused tests inject shorter values. The thread owns clones of the
probe, drive cache, shared discovery state, event sender, and a stop receiver.
It does not own or lock the full workspace. `Workspace` drop signals stop and
joins the thread; one in-flight browse may finish before shutdown.

This keeps native multicast in `helm-platform` and keeps `helm-cli discover`
one-shot. A menu-owned command loop was rejected because it repeats lifecycle
logic in the frontend and stops when the menu closes. A new streaming platform
trait was rejected because it couples core to backend-specific add/remove
semantics that Slice 4 does not require.

### Share only the bounded discovery snapshot

The cached result becomes a small `Arc<Mutex<...>>` holding the existing
candidate/error result plus a monotonic generation. Both one-shot commands and
the worker use one pure normalization function for mapping, sorting,
deduplication, correlation, and caps. `Query::DiscoveredLocations` clones this
bounded snapshot and performs no socket or drive probe.

The worker reads the shared `DriveCache` when mapping SMB correlation. It does
not refresh drives itself; an explicit locations refresh remains the owner of
OS mount enumeration, and the next browse observes the refreshed cache.

### Emit one recoverable global invalidation

A changed normalized snapshot increments its generation. The worker updates the
cache immediately, then publishes `LocationsChanged { generation }` through the
existing fan-out bus. Equivalent snapshots do not increment or emit. Changes
inside the debounce window collapse into one later event naming the newest
generation. The event carries no candidates or errors; a missed event recovers
by querying `DiscoveredLocations`.

`LocationsChanged` is global, like `JobUpdated`, so it has no invented pane or
tab. Exhaustive Rust and TypeScript matches, the JSON Schema snapshot, and
generated frontend types must change together.

### Desktop starts the lifecycle and the menu only reads

`ShellState` starts continuous discovery after production or acceptance probe
injection is complete and before the event pump subscribes. Event-bus replay
covers an initial result published during startup. The frontend registers one
locations-event listener, increments a revision signal, and lets a mounted
Locations overlay re-query `DiscoveredLocations`. Opening the menu loads
mounted/saved rows and the current discovery cache; it no longer executes the
synchronous discovery command.

The worker runs for the desktop workspace lifetime. This avoids a new public
start/stop command or hidden "recently opened" lease in this slice. The refresh
interval limits idle traffic; a later measured battery policy can add pausing
without changing the event/query contract.

### Fake discovery scripts snapshots for deterministic evidence

The socket-free fake can return a finite sequence of snapshots, then repeat the
last. Tests assert browse calls, cache generations, and event counts; time is
used only as a bounded wait for worker scheduling, never as a performance
threshold. The desktop networking autorun begins with no service and later
returns candidates, proving worker → cache → event → query → rendered action.

## Risks / Trade-offs

- **A one-shot browse blocks its worker thread until timeout** → it never holds
  the workspace mutex, every call is bounded, and shutdown waits for at most the
  active browse.
- **Repeated daemon setup costs power/network traffic** → production uses one
  conservative refresh interval and one worker; battery-aware pausing is
  deferred until it can be measured.
- **Event bursts can make the menu re-query repeatedly** → equal snapshots emit
  nothing and changed snapshots are debounced; query payload remains capped.
- **A startup event can precede the webview listener** → the current snapshot is
  queried on menu open and the event bus retains its bounded replay behavior.
- **One-shot command and worker can overlap** → both publish through the same
  synchronized cache/generation helper, so each complete snapshot replaces the
  prior one atomically.

## Migration Plan

No persisted data changes. Ship the additive event variant, regenerated types,
worker, and desktop consumer together. Rollback removes the worker and event
consumer and restores menu-owned `locations.discover`; the existing cache and
one-shot CLI remain compatible.

## Open Questions

None for Slice 4. Extra protocols, mount assistance, reconnect policy, and a
measured battery-aware pause policy remain separate planned work.
