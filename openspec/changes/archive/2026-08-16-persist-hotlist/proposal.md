## Why

The directory hotlist is currently stored only inside one running `Workspace`, so every favorite disappears when Helm closes. A hotlist is durable user data and must survive restarts without being coupled to transient pane/session state.

## What Changes

- Add a core-owned, versioned `hotlist.toml` store with typed validation and atomic writes.
- Load the store into each interactive workspace and persist `hotlist.add` immediately without claiming success when a write fails.
- Attach the same store policy in desktop, CLI, and TUI shells; expose path overrides for isolated tests and machine-local configuration.
- Add `query hotlist` to the headless workspace script and prove persistence across two separate CLI processes.
- Prove the real desktop hotlist survives a native process restart and remains usable for navigation.
- Surface a desktop/TUI diagnostic when the hotlist store cannot be resolved or loaded.

## Capabilities

### New Capabilities

- `hotlist-store`: The versioned TOML schema, validation, ordering, atomic write, and default-path contract for durable directory favorites.

### Modified Capabilities

- `workspace-session`: Replace the in-memory-only hotlist contract with store-backed load, add, query, and navigation behavior.
- `frontend-api`: Add typed hotlist store failures to the transport error contract.
- `desktop-shell`: Resolve, attach, isolate, and diagnose the desktop hotlist store.
- `desktop-overlays`: Require the hotlist picker to show entries after a real desktop restart.
- `helm-cli-ls`: Add the hotlist store override and `query hotlist` to the actual headless workspace loop.
- `helm-tui`: Attach and diagnose the shared hotlist store even though a TUI hotlist picker remains out of scope.

## Impact

Affected code spans `helm-core` storage/workspace/error mapping, the snapshot-guarded `helm-api` error enum, CLI workspace scripting, desktop and TUI shell startup, store-isolation helpers, the real WebKit harness, examples, and user/runtime documentation. No new dependency is required. Existing `HotlistEntry` and `Query::Hotlist` wire shapes remain unchanged.

## Decision record

This change is recorded as ADR-0078
([docs/adr/0078-hotlist-favorites-use-a-separate-immediate-write-store.md](../../../../docs/adr/0078-hotlist-favorites-use-a-separate-immediate-write-store.md)).
