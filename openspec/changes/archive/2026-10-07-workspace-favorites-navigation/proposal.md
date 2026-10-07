## Why

Helm's Ctrl+D dialog has no search or visible toolbar entrance, and saving two folders with the same basename replaces the first favorite. Folder navigation deserves a complete, predictable workflow before the final terminal refresh, with the desktop design and interactive preview already available for review.

## What Changes

- Add one cohesive change at workspace-refresh order **8b**, after `workspace-find-redesign` (8a), transitively after network recovery (8), and before `workspace-tui-redesign` (9). Split delivery into tested tasks within this change; storage, navigation and desktop integration share one contract.
- Replace the Hotlist dialog with searchable **Favorites & folders**, entered through Ctrl+D, a labeled Favorites toolbar button, each pane's path bar, Locations and existing command discovery. Keep saving and management separate from opening the picker.
- Search saved names, aliases, groups and paths, session-only recent folders, and open tabs through bounded core queries. Support explicit paths and asynchronous bounded local folder completion.
- Add explicit captured pane/tab targets for open here, new tab, other pane, new tab in other pane and existing-tab switching. Preserve source selection and focus when navigating the other pane.
- Add stable favorite IDs, collision-safe save/edit/remove/reorder/group/alias/quick-key management, conflict-aware writes and Undo. Remote favorites reference saved connection IDs plus relative paths and reuse connection/recovery flows.
- **BREAKING:** replace name-keyed overwrite semantics with stable identity; ambiguous legacy names return typed errors. Introduce a v2 hotlist store with recoverable v1 migration, versioned API changes and coordinated consumer/snapshot updates.
- Add native desktop and headless CLI acceptance, migration/race/failure regressions and bounded-work/latency checks. Update the existing TUI change to consume the completed contracts and own its terminal picker presentation.

## Capabilities

### New Capabilities

- `folder-navigation`: shared folder search, bounded recents/completion, explicit pane/tab navigation and durable remote-favorite resolution.

### Modified Capabilities

- `hotlist-store`: stable record IDs and targets, v2 migration, collision-safe transactions, revision checks, validation and example schema.
- `workspace-session`: ID-addressed favorites, no accidental overwrite, captured add/go targets and durable failure behavior.
- `frontend-api`: paged favorites/navigation/completion queries, revision/identity/error contracts and explicit activation arguments.
- `command-registry`: discoverable favorite management, recent-folder controls, navigation actions and picker-scoped binding metadata.
- `desktop-overlays`: searchable Favorites & folders, visible entrances, separate manager, pane targeting, accessible focus/recovery and visual acceptance.

## Impact

Touches `helm-core`, `helm-api`, CLI workspace commands, desktop gateway/toolbar/pane/overlays and generated bindings; TUI consumes the schema and commands here and gains the full picker in order 9. Reuse the network chain's saved identities, connection coordinator and typed routes; no new provider, auth system, dependency or global index is selected. ADR-0078's immediate separate store remains, but its name identity/update policy needs an ADR amendment at archive.

Design: [FAVORITES.md](../../../../design/workspace-refresh/FAVORITES.md), [research](../../../../design/workspace-refresh/FAVORITES-RESEARCH.md), [interactive preview](../../../../design/workspace-refresh/favorites-preview.html). Preview evidence is synthetic and does not approve runtime visuals or prove native behavior. Planning e2e was `notApplicable`; predecessors are archived and synced. Implementation product-loop results and delegated production visual acceptance are recorded in [e2e.md](e2e.md).

## Non-goals

Saved folder pairs, a permanent favorites bar/sidebar, frequency ranking, durable cross-session recents, competitor import, cross-device sync, OS-global access, live remote completion, and using favorites as copy/move drop targets remain deferred. Do not reopen the completed shell redesign or change file-operation semantics.

## Decision record

This change is recorded as ADR-0119 ([stable typed identity and serialized v2 transactions](../../../../docs/adr/0119-favorites-use-stable-typed-identity-and-serialized-v2-transactions.md)), amending ADR-0078's identity/single-writer assumptions, and ADR-0120 ([bounded folder navigation and captured intents](../../../../docs/adr/0120-core-owns-bounded-folder-navigation-and-captured-intents.md)).
