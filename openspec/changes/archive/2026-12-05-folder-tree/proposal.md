## Why

Helm has no folder tree. Favorites, Go To, alias paths and suggestions serve people who already know where they are going; nothing helps someone explore an unfamiliar drive, share or project layout by opening branches one at a time. Every competitor reviewed has one: Total Commander's separate tree panel (`Ctrl+Shift+F8`: one tree for both panels, one per panel, off), its in-panel tree (`Ctrl+F8`) and its tree dialog (`Alt+F10`); the Directory Opus folder tree with several branches open at once; the Explorer and Finder sidebars. It is the most visible gap a Total Commander user meets on day one (`docs/roadmap.md` §8, December 2026 review).

The in-flight `branch-view` change is a different thing: it flattens every descendant *file* into one list. The folder tree shows *folders only*, one level at a time, and only where the user asks.

## What Changes

- **Core-owned folder tree.** `helm-core` owns one workspace tree store (the folders loaded so far, keyed by serving mount and path) and a light view state per visible tree (expanded nodes, tree cursor, which pane it follows). Frontends read it through bounded windows of visible rows, as they read listings.
- **Loads only on demand.** A node's subfolders load only when that node is expanded, or when it is an ancestor of the followed pane's folder and must be shown. Siblings, the current folder's own subfolders and anything deeper are never read ahead. Each load is an ordinary cancellable listing session with the existing slow/stalled deadlines; it never touches the pane's listing path. With the tree off, Helm does no tree work at all.
- **Bounded.** At most 10,000 subfolders kept per node (the rest reported as a count with "open in pane"), at most 100,000 retained tree nodes per workspace (each loaded folder and each subfolder row it keeps) with least-recently-used eviction of collapsed branches, at most 4 concurrent node loads (2 per serving mount), windows of at most 256 rows.
- **Any provider.** Works on local disks, OS-mounted shares, SFTP and other remote providers, and archives the pane has already opened. Each node reports loading, slow, stalled, failed or unavailable with a typed reason. The tree never connects, mounts an archive or starts its own retry; it lists only through mounts that already exist and never keeps an archive mounted.
- **Follows the pane.** The tree is rooted where the pane's breadcrumb trail starts (the drive, filesystem root, share or connection) and reveals the followed pane's folder whenever it changes. Moving the tree cursor does not navigate; `Enter` opens the node in the followed pane, `Shift+Enter` in the other pane, through shared folder activation.
- **Three presentations of one model, matching TC:** a tree panel with layout `off` / `shared` / `per_pane` (`Ctrl+Shift+F8` cycles, persisted as the `ui.folder_tree` setting); an in-pane tree on the active tab (`Ctrl+F8`, opens nodes in the other pane like TC); `Alt+F10` focuses the tree, showing a temporary one when the layout is off (TC's tree dialog).
- **Keyboard first.** In tree focus `Up`/`Down`/`Home`/`End`/`PgUp`/`PgDn` move, `Right` expands (or goes to the first child), `Left` collapses (or goes to the parent), `Ctrl+R` reloads the node, `Esc`/`Tab` return to the pane. Bindings are keymap data resolved in core.
- **Reachable headless (P2).** `helm-cli workspace` gains `query tree <view>` and `wait-tree`; every tree command runs through `exec tree.*` and the typed `FolderTree` query and `FolderTreeChanged` event.

## Capabilities

### New Capabilities

- `folder-tree`: Core tree store and views, on-demand bounded node loading, provider states, following the pane, tree commands, opening nodes in either pane, headless CLI access.

### Modified Capabilities

- `workspace-session`: the event bus also carries tree invalidations; leaving an archive unmounts it regardless of tree nodes, which are dropped.
- `keymap`: `Ctrl+F8`, `Ctrl+Shift+F8` and `Alt+F10` in the default map, plus tree-focus bindings.
- `settings-store`: typed `[ui] folder_tree` layout setting.
- `frontend-api`: additive `FolderTree` query, tree view addressing, row shape and `FolderTreeChanged` event (snapshot bump).
- `desktop-shell`: tree panel column(s), focus routing and accessible tree rendering from core windows.
- `file-panel`: in-pane tree mode on a tab without losing its folder route.
- `helm-tui`: terminal tree panel and in-pane tree within the adaptive layout.

## Impact

- `crates/helm-core`: new `folder_tree` module (store, views, load scheduler on top of `ListingSession`), `tree.*` commands, keymap data (`default.toml`, tree-focus bindings), settings field, snapshot updates.
- `crates/helm-api`: additive query, result, event and view/row types; schema snapshot.
- `crates/helm-testkit`: no new harness; tests use `FakeVfs` with counting doubles, scripted delays, fault injection and the stepped test clock.
- `apps/helm-cli`: `query tree`, `wait-tree`, product-loop tests; `settings set ui.folder_tree`.
- `apps/helm-desktop`: tree panel component, in-pane tree mode, Settings row, regenerated API types.
- `apps/helm-tui`: tree rendering and narrow-terminal fallback.
- No new dependency (`docs/tech-stack.md` unchanged). An ADR records the store/view split and the no-watcher refresh policy at archive.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`, `docs/running-helm.md`, `docs/ARCHITECTURE.md` §7.1, `docs/agent-settings-guide.md`, `docs/settings-ux.md` quick check, `docs/roadmap.md` §8 status.

## Decision record

This change is recorded as ADR-0172 (docs/adr/0172-folder-tree-one-store-many-views-no-watchers.md).
