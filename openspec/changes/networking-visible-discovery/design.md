## Context

`helm-platform` already performs one-shot SMB/SFTP mDNS discovery and core maps
services into candidates, but the registered `locations.discover` handler discards
that value. ADR-0056 establishes the product pattern for this exact defect class:
commands change workspace state and bounded queries expose the result. The desktop
Locations menu already merges mounted Locations and saved connections, and pane
chrome already carries typed provider kind plus a core-owned label.

Native drive enumeration already checks each candidate root and caches the result.
Today an inaccessible network mount becomes only an error and can disappear, while
healthy network entries are projected as Unknown. Reusing the cached inspection
fact avoids a second query and keeps the frontend read path free of storage I/O.

## Goals / Non-Goals

**Goals:**

- Make one-shot discovery observable through the public API and usable in the
  desktop drive menu without delaying mounted/saved rows.
- Keep candidates bounded, non-secret, and separate from registered Locations.
- Route SFTP candidates into the existing connection flow and correlated SMB into
  the existing open flow.
- Make remote provider identity and cached network reachability truthful at a glance.
- Prove the whole desktop command → cache → query → menu path with fake network data.

**Non-Goals:**

- Continuous browsing/events, WS-Discovery, more service types, WebDAV/FTP providers,
  in-app SMB mounting, assisted-mount dialogs, session auto-reconnect, remote latency,
  pane-edge tint, or new dependencies.

## Decisions

### Command writes a bounded cache; query reads it

`locations.discover` will replace a workspace-owned snapshot capped at 128 unique
candidates. Deduplication uses service kind, normalized host, port, and instance name;
sorting is deterministic. Successful candidates and typed per-service errors coexist.
`Query::DiscoveredLocations` returns a transport-neutral mirror of that cached data and
never opens sockets itself.

This was chosen over returning a value from the registry handler because command
handlers discard values by convention (ADR-0056), and over a query that performs the
browse because that would hide mutation and make repeated reads unexpectedly slow.

### The menu has two independent load phases

The existing Locations/Connections queries populate the menu immediately. A second
resource executes `locations.discover`, then queries the cached snapshot and appends a
last Discovered section. Only that section owns browsing/error copy. Closing the menu
cancels UI publication; it does not invent cancellation for the synchronous one-shot
platform probe.

SFTP candidates close the menu and open the current Connections overlay with a typed
prefill. Correlated SMB candidates call `locations.open`. Unmounted SMB candidates are
visible but inert with `Mount with OS`, because adding `Mount...` before slice 6 would
be a false action. Search considers label, host, service type, and port while section
order preserves source priority.

### Remote labels stay core-owned

Direct SFTP mounts use `user@host` (and a non-default port when needed). Connecting a
saved entry replaces that mounted Location label with the saved nickname. Pane chrome
matches SFTP paths against mounted remote roots and returns the longest match. The
frontend selects only the Network/Sftp accent from `ProviderKind`; it never composes a
server label.

This was chosen over looking up saved connections in the frontend because it would
split product identity across clients and fail P2.

### Cached inspection facts drive availability

Platform enumeration will keep a network candidate entry when metadata/read-directory
inspection gives a deterministic access failure, alongside its existing typed error.
Core derives one cached reachability input per Location: reachable, unavailable, or
inconclusive. The pure availability function maps that input without a provider, clock,
or probe. No query performs new storage I/O.

This was chosen over a second `metadata`/`statfs` call from core because dead network
mount calls can block and would duplicate work already owned by `DriveCache`.

### Public contract and product evidence

The additive discovery DTO/query changes the `helm-api` schema snapshot and generated
TypeScript. `helm-cli query` gains the exhaustive query/result spelling so the API
remains headless. The existing desktop locations-menu acceptance rig gains an
e2e-featured FakeDiscovery fixture and asserts an actionable discovered SFTP row, the
prefilled connection form, the real remote label, and an unavailable network row.

## Risks / Trade-offs

- **A synchronous browse can hold the workspace command lock for its timeout** → the
  menu renders local rows first and uses a short explicit timeout; continuous
  background ownership remains slice 4.
- **Retaining an inaccessible network mount changes prior enumeration output** → only
  network candidates with deterministic access failure are retained; the typed error
  remains and open still fails through the normal VFS path.
- **Saved nickname could be lost on direct reconnect paths** → the named-connect helper
  is shared by manual saved connect and auto-reconnect, with regression tests.
- **The browser could publish a late result after close/reopen** → scope publication to
  the mounted overlay resource and ignore cleanup-time completion.

## Migration Plan

No persisted data migration is required. The API addition is additive, generated types
and snapshots update in the same commit, and rollback removes only the new cached query
surface and presentation behavior. Existing `helm-cli discover`, saved connections,
and OS mount workflows remain compatible.

## Open Questions

None for slices 1–3. The open decisions in `docs/networking-plan.md` belong to later
ADR-led slices and are explicitly out of scope here.
