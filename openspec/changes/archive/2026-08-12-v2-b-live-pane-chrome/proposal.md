## Why

The desktop still hides core-owned listing state behind inert pane chrome: users cannot see or click sort state, navigate typed breadcrumbs, assess locations honestly, or edit a live quick filter. This second sequential V2-b change exposes those existing semantics without moving listing, count, availability, or provider policy into SolidJS.

## What Changes

- Add a bounded, tab-addressed pane-chrome query carrying logical path, cumulative typed breadcrumb targets, layered provider identity, core sort/filter state, and no listing total.
- Define non-exhaustive VFS provider identity separately from the exhaustive, schema-versioned API mirror; core owns conversion, stable labels, longest-prefix mount resolution, and Local-only Location refinement.
- Add a pure cached-fact availability projection and stable location identity to typed locations/connections; keep `connected` and mounted/action state separate, with disconnected and unprobed state reported as Unknown rather than offline.
- Add accessible Name/Size/Modified sort-button groups, provider breadcrumb chrome, listing lifecycle presentation, and live quick-filter editing backed by existing core commands and the exact displayed bounded window/count.
- Register no-op `ui.quick_filter_open`, bind Ctrl+F to it, and retain unbound `nav.quick_filter {pattern}` for headless use.
- Make one workspace-wide desktop `CoreCommandGateway` the mandatory entry for every product core `Command` and registered `Execute` dispatch. A one-off command occupies one exclusive queue unit; an addressed chrome action occupies one atomic unit spanning activation → confirmation refresh → cancellation check → mutation → chrome/window refetch. Retain per-pane tokens only for coalescing/stale presentation and add no addressed mutation command.
- Add API/registry/keymap snapshots, all exhaustive consumers/generated TypeScript, actual-CLI-binary grammar and fresh-query acceptance, pure cross-pane race/state tests, and a dedicated real-WebKit product loop with exact accessibility/focus assertions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `vfs-provider`: Providers expose lower-layer typed identity and MountTable resolves it for a logical path.
- `locations`: Locations/connections expose pure cached availability and common identity while retaining mounted/connected action facts.
- `workspace-session`: A bounded pane-chrome snapshot without a total is queryable by opaque tab id and quick-filter opening is a UI no-op.
- `frontend-api`: Layered provider, pane-chrome, and availability shapes cross the snapshot-guarded boundary.
- `command-registry`: Quick-filter UI entry and functional filter commands remain distinct and enumerable.
- `keymap`: Ctrl+F opens the quick-filter editor without dispatching an empty pattern.
- `file-panel`: Panels render live core-owned sort, breadcrumb, filter, exact-window count, and listing lifecycle chrome without altering virtual-list semantics.
- `desktop-shell`: One workspace-wide `CoreCommandGateway` exclusively orders every product core command dispatch and makes addressed chrome sequences atomic.
- `desktop-discoverability`: Exact accessible pane chrome is provider-labelled, responsive, and availability-honest.
- `desktop-playwright`: A dedicated real-WebKit fixture proves live chrome, attributes, announcements, and focus through the product.
- `shell-acceptance`: Acceptance observes fixture-derived domain effects rather than presentation-only changes.
- `helm-cli-ls`: The actual CLI binary exposes pinned pane-chrome/connections grammar and fresh-query evidence.

## Impact

Touches `helm-vfs` provider implementations and mount resolution; `helm-core` workspace, locations/connections, registry, keymap, and dispatch; `helm-api` schema/snapshots; every exhaustive `Query`/`QueryResult` consumer (`helm-cli`, `helm-tui`, desktop bridge, generated TypeScript); desktop panel components, workspace-wide orchestration, styling, and real-WebKit fixtures. It adds no dependency, network probe, timer, status event, unbounded query/count scan, path-byte redesign, or new mutation command.

## Decision record

This change is recorded as ADR-0068 (docs/adr/0068-one-desktop-gateway-owns-core-command-dispatch.md).
