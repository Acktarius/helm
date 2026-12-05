# 0172. Folder tree: one workspace store with light views, refreshed without OS watchers

- **Status**: Accepted
- **Date**: 2026-12-05
- **Area**: Folder tree (`helm-core`, `helm-vfs`, `helm-api`, CLI, TUI, Desktop)
- **Related**: openspec/changes/archive/2026-12-05-folder-tree/, ADR-0002, ADR-0074, ADR-0120

## Context

Helm needed Total Commander's three folder tree presentations — a separate tree panel (one shared or one per pane, `Ctrl+Shift+F8`), a tree in place of a pane's file list (`Ctrl+F8`) and a tree that takes focus on demand (`Alt+F10`) — on every provider, local and remote, without slowing pane listings (P1). A tree touches the two most expensive things a file manager does: reading folders and watching them. A per-view tree, read-ahead for "has subfolders" markers, or an OS watcher per expanded node would multiply reads, memory and watch descriptors with each layout.

## Decision

1. **One tree store per workspace, many light views.** The store holds loaded nodes keyed by serving mount and path, with their child folder rows and load state. Views (`Shared`, `Side(left|right)`, `Tab(id)` for the in-pane tree, and the temporary `Alt+F10` tree) hold only root, expanded set, cursor and followed pane. The store exists only while a view does. Frontends read bounded windows through `Query::FolderTree` and refresh on the invalidation-shaped `Event::FolderTreeChanged`; no frontend holds tree data beyond its window.
2. **Reads happen only on demand.** A visible tree reads the root and the strict ancestors of the followed folder; the followed folder stays collapsed; expand and reload are the only other reads. Loads are ordinary cancellable listing sessions filtered to folders, scheduled at most 4 per workspace and 2 per mount, and cancelled by collapsing. They call the new `VfsProvider::list_without_recovery` so a tree read never starts or joins remote reconnection. Bounds: 10,000 subfolders per node, 100,000 retained nodes per workspace (least-recently-used eviction of collapsed, invisible branches), 256-row windows.
3. **Freshness comes from what core already knows, not from watchers.** Loaded children change only through their own reload, a completed pane listing of the same folder, that listing's watch patches, and Helm job completions that create, rename, move or delete folders. Folders that no pane shows may be stale until reloaded (`Ctrl+R` in the tree); the user guide says so.

## Alternatives considered

- **A tree per pane owning its own nodes** — rejected: with `per_pane` it doubles reads and memory for the same folders and makes eviction per-view guesswork.
- **OS watchers on expanded nodes** — rejected: watching every expanded branch exhausts OS watch descriptors (the same reason Branch View avoids them) and adds a second refresh path that disagrees with pane listings.
- **"Has subfolders" markers before expansion** — rejected: it needs one read per child folder, the read-ahead this design forbids, and is ruinous on remote providers.
- **A dedicated folders-only provider call** — deferred: reusing listing sessions keeps streaming, deadlines, cancellation and fault typing already tested; a folders-only list can later sit behind the same store.

## Consequences

### Positive

- One read per folder however many trees show it; a tree costs nothing while off. Release benchmark: pane listing of 102,000 entries took 150.4 ms with the shared tree visible and 151.0 ms with it off (`docs/benchmarks.md` § Folder tree).
- Every presentation (CLI `query tree` / `wait-tree`, TUI, Desktop) reads the same core state, so behaviour is testable headless (P2).
- Remote trees never trigger reconnects; slow and stalled loads are visible and cancellable.

### Negative

- Folders changed outside Helm and not shown in any pane can be stale until reload.
- Expanding a folder with many files reads all of its entries to find the folders — the same cost as opening it in a pane, and only on request.
- Links whose target kind the listing does not report are not shown in the tree.

### Neutral

- Only the layout setting `ui.folder_tree` (`off` | `shared` | `per_pane`, default `off`) persists; expanded branches and tree width do not.

## References

- Archive: `openspec/changes/archive/2026-12-05-folder-tree/` (proposal, design Decisions 1–10)
- Specs: `openspec/specs/folder-tree/spec.md`, `openspec/specs/frontend-api/spec.md`, `openspec/specs/settings-store/spec.md`, `openspec/specs/keymap/spec.md`, `openspec/specs/file-panel/spec.md`, `openspec/specs/desktop-shell/spec.md`, `openspec/specs/helm-tui/spec.md`
- User guide: `docs/user-guide.md` § Folder tree
