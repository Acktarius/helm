## Why

Helm can discover LAN SFTP and SMB services, but the shipping desktop cannot show
or use those results. Remote panes also hide which server they point at, and cached
network mounts never distinguish a reachable share from a known disconnected one.

## What Changes

- Make `locations.discover` publish a bounded, deduplicated candidate snapshot and
  expose that snapshot through a dedicated frontend query.
- Add a non-blocking Discovered section to the Alt+F1/F2 Locations menu. SFTP rows
  prefill the existing connection form; correlated SMB rows open their mounted
  Location; unmounted SMB rows honestly defer mounting to the OS.
- Refine SFTP pane identity to a saved nickname or direct server identity and
  accent Network/SFTP provider chips.
- Preserve deterministically unavailable network mounts in the cached drive
  snapshot and project their reachability without new I/O in the query path.
- Extend deterministic core, API, desktop, platform, and product-loop coverage.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mdns-discovery`: command-driven one-shot discovery publishes a bounded cached
  snapshot with partial errors for frontend consumers.
- `frontend-api`: a workspace-scoped query exposes cached discovery candidates and
  errors with a snapshot-guarded wire shape.
- `desktop-overlays`: the Locations menu streams discovered rows after its immediate
  mounted/saved rows and routes each candidate to an honest next action.
- `file-panel`: Network and SFTP provider chips are visually distinct and SFTP
  labels name the mounted server/connection.
- `platform-drives`: known inaccessible network mounts remain cached with a typed
  unavailable fact instead of disappearing.
- `locations`: availability projects cached network reachability, and mounted SFTP
  labels preserve a saved nickname when one exists.

## Impact

The change touches `helm-platform` drive/discovery facts, `helm-core` workspace and
provider identity, the public `helm-api` query schema, `helm-cli` query exposure,
and the Tauri/SolidJS Locations and connection overlays. Generated TypeScript and
API snapshots change deliberately. No new dependency, service type, background
browse task, credential policy, SMB provider, or mount command is introduced.

## Decision record

This change is recorded as ADR-0085
(`docs/adr/0085-network-state-is-command-written-and-query-read.md`).
