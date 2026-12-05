## Context

See `proposal.md`. Helm's panes read bounded windows of core-owned listings (ADR-0002), enumerations are cancellable streaming sessions with provider-aware slow/stalled deadlines (`listing-engine`, `listing-deadlines`), tabs can carry overlay modes that keep their folder route (Find results, ADR-0074; Branch View in flight), breadcrumbs are rooted at the covering Location without probing (`frontend-api`), and folder activation into a captured pane/tab is shared (`folder-navigation`, ADR-0120). The tree is built from these parts. It adds no dependency and one provider method, `VfsProvider::list_without_recovery` (see Decision 2).

Total Commander has three tree presentations: a separate tree panel cycled by `Ctrl+Shift+F8` (one tree for both panels, one per panel, off), a tree shown in place of a panel's file list (`Ctrl+F8`, where the other panel shows the chosen folder) and a modal tree dialog (`Alt+F10`). Directory Opus keeps several branches expanded at once; Explorer and Finder put a tree or sidebar beside the list.

## Goals / Non-Goals

**Goals:**
- Explore folders one level at a time on any provider, with several branches expanded at once.
- No read-ahead: a folder's contents are read only when the user expands it or it is an ancestor of the followed pane's folder.
- No cost when the tree is off, and no effect on pane listing speed when it is on (P1).
- All three TC presentations from one core model, with TC chords (P3).
- Fully drivable and testable headless (P2, P4).

**Non-Goals:**
- File operations on tree nodes (copy, move, delete, rename, new folder, drag and drop onto nodes). The tree is for navigation; open the node in a pane to act on it.
- An Explorer-style multi-root tree ("This PC", all drives, all connections at once). The tree shows the root of the followed pane's location; `Alt+F1`/`Alt+F2` and Locations switch drives.
- "Has subfolders" markers before expansion. Knowing that needs one read per child folder, which is exactly the read-ahead this change forbids.
- OS file watchers on tree nodes.
- Persisting expanded branches across restarts. Only the layout setting persists.
- Expanding archives from the tree, connecting remotes from the tree, or a separate retry scheduler.
- Type-to-jump inside the tree, tree sorting other than by name, and following the tree cursor automatically (see Open Questions).

## Decisions

1. **One workspace store, light per-view state.**
   The store holds loaded nodes keyed by serving mount and `VPath` (name, hidden flag, kind, child list, load state, last-used time). Views are `Shared`, `Side(left|right)` and `Tab(tab_id)` for the in-pane tree; each holds only its root, expanded set, cursor and followed pane.
   - *Rationale:* a shared tree and two per-pane trees often show the same folders; one store means one read per folder, one memory bound and one place to reconcile changes. Views stay cheap enough to create when a layout or mode changes.
   - *Alternative rejected:* a tree per pane owning its own nodes. It doubles reads and memory with `per_pane` and makes eviction per view guesswork.

2. **Node loads are listing sessions, filtered to folders.**
   Loading a node opens a `ListingSession` for that folder on the workspace mount table under the budget `listing-deadlines` picks, keeps entries whose type is a directory or a link the listing already reports as pointing to a directory, then drops the session.
   - *Rationale:* reuses streaming, deadlines, cancellation, fault typing and provider budgets that are already tested. One new `VfsProvider` method, `list_without_recovery`: the default forwards to `list`; SFTP, the only provider that reconnects inside `list`, overrides it to list without starting or joining transport recovery, so the tree never reconnects a remote. Tree loads call it on the provider resolved through the mount table; pane listings keep `list`. A "folders only" list could come later as an optimization behind the same store.
   - *Trade-off:* listing a folder with many files reads all of its entries to find its folders. That is the same cost as opening it in a pane, and it happens only on request.
   - Links whose target kind the listing does not report are not shown; resolving them would be one metadata call per entry.

3. **What gets read, exactly.**
   When a tree becomes visible, and whenever its followed folder changes, the store loads the root and each strict ancestor of the followed folder that is not loaded yet. It does not load the followed folder itself (the pane is already reading it; the node stays collapsed until the user expands it), siblings' contents, or anything deeper. Explicit expand and reload are the only other loads. When the followed folder is the root, the root load reads the same folder the pane reads once more; that one duplicate read is accepted.
   - Scheduling: at most 4 node loads at a time per workspace and 2 per serving mount. Expand and reload of the node under the tree cursor go first, then reveal ancestors, then the rest in request order. A queued or running load is cancelled when its node is collapsed before it lands, or when it was a reveal load for a folder the pane has since left.

4. **Bounds.**
   10,000 subfolders kept per node in name order (bounded selection while streaming); the node reports the omitted count and offers "Open in pane". 100,000 retained tree nodes per workspace, counting each loaded node and each subfolder row it keeps (child rows are what cost memory; a node count alone would allow 100,000 × 10,000 rows); above that, collapsed branches that no view shows and that are not on any reveal path are evicted, least recently used first, and reload on next expand. Window queries return at most 256 rows. These are starting numbers, measured in `helm-cli bench` and tuned there.

5. **Freshness without watchers.**
   Loaded children change only through: the node's own reload; a completed pane listing of the same folder (its folder rows replace the node's children, no I/O); watch patches of a pane listing for that folder (folders added, removed, renamed); Helm job completions that create, rename, move or delete folders under a loaded node (the node is marked stale and reloads if expanded and visible, otherwise on next expand).
   - *Rationale:* watching every expanded node would exhaust OS watch descriptors, matching Branch View's decision. Folders no pane shows can be stale until reload; the user guide says so.

6. **Root and following.**
   The root is the place the pane's breadcrumb trail starts (covering Location rule, cached registry only): a drive or filesystem root, an OS-mounted share, or a remote connection root. Only a Network or Remote Location supplies the root, as in the breadcrumb; otherwise the root is the enclosing mount, resolved through archives from the mount table. On Windows the breadcrumb starts at the drive list `/`, which no provider lists, so the tree roots at the drive instead (found during the group 4 product loop). A shared tree follows the active pane; a per-pane tree follows its own pane; an in-pane tree follows its own tab's folder. If the followed route is inside an archive, the archive file appears as a node on the reveal path only, with children read from the mount the pane created. Catalogue routes (network browser) and other non-folder routes show a "no folder tree here" state. Ancestors of the followed folder are shown even when hidden; other hidden folders follow the followed tab's hidden setting. Children sort in the listing engine's natural, case-insensitive name order.

7. **Opening is shared activation; cursor moves do not navigate.**
   `tree.open {"target":"default"|"other"}` captures the node's route and the target pane/tab and goes through shared folder activation (fail-before-replace for local folders, no synchronous preflight for remote ones, same-folder no-op, stale-intent refusal). `default` is the followed pane for a tree panel, and the other pane for an in-pane tree (TC's `Ctrl+F8` behaviour). `other` is the opposite one; for an in-pane tree that navigates its own tab and leaves tree mode.
   - *Rationale:* navigating on every cursor step would start a listing per key press, on remote providers too. Mouse users get Explorer behaviour: a click on a node name opens it.

8. **Three presentations, one model.**
   - `ui.folder_tree` = `off` | `shared` | `per_pane` (default `off`). `tree.panel_cycle` (`Ctrl+Shift+F8`) cycles off → shared → per_pane → off through the typed settings command.
   - `tree.pane_toggle` (`Ctrl+F8`) turns the active tab into an in-pane tree and back, keeping the tab's folder route, history, cursor and selection, like other tab overlays. It is refused with a typed reason while the tab shows Find results or Branch View, so neither is discarded by accident.
   - `tree.focus` (`Alt+F10`) moves keyboard focus to the tree that follows the active pane. With the layout `off` it shows a temporary shared tree that closes when focus returns to a pane or after `Enter` opens a node (the hidden command dock already works this way).
   - Focus in a tree never changes which pane is active.

9. **Keys.**
   Pane scope: `Ctrl+F8`, `Ctrl+Shift+F8`, `Alt+F10` (all unbound today). Tree scope: cursor keys, `Right`/`Left` expand/collapse, `Enter`/`Shift+Enter` open, `Ctrl+R` reload, `Esc`/`Tab` return focus. Tree-scope bindings are keymap data resolved in core, like picker-scope bindings, and are snapshot-guarded. `Alt+F10` shows a panel instead of a modal dialog; the outcome (pick a folder, `Enter` goes there) matches TC, and `docs/tc-migration.md` notes it. No §7.2 deviation row is needed because no TC chord changes meaning.

10. **Wire shape.**
    `Query::FolderTree { view, offset, len }` returns rows (node id, name, path, depth, kind folder/archive/link, hidden, state, is the followed folder, has the cursor), plus total visible rows, generation, root label and route, followed pane, cursor index and pending-load count. Node states: `not_loaded`, `loading` (`streaming`/`slow`/`stalled`), `expanded`, `collapsed`, `no_subfolders`, `truncated { omitted }`, `failed { error }`, `unavailable { reason }`. `Event::FolderTreeChanged { view, generation }` is invalidation-shaped. Node ids are opaque and stable while the node stays loaded; commands also accept a `path` so scripts need not hold ids.

## Desktop reference

The desktop tree follows `design/workspace-refresh/folder-tree-preview.html` (frames F01–F09) and its walkthrough `FOLDER-TREE.md`, approved by the user on 2026-12-05 with all four recommended decisions: blue row fill for the followed folder and a brass outline for the tree cursor (both kept when they coincide); the temporary `Alt+F10` tree in the shared tree's position with a tinted "Temporary tree" heading, a close button and an Esc hint; both per-pane trees kept at 960×720 (about 166 px start width, reduced indentation, file lists keep Name and Size); the "Folder tree" Settings row under Appearance with a live miniature.

## Risks / Trade-offs

- [Expanding a folder with hundreds of thousands of files reads all of them] → Same cost as opening it in a pane; streaming, slow/stalled indicators, cancel by collapsing, and only on request.
- [Reveal on a deep remote path does several reads in a row] → Only missing ancestors are read, at most 2 at a time per mount, cancelled when the pane moves on, never on the pane's listing path.
- [Stale nodes for folders no pane shows] → Documented; reload is one key; Helm's own operations and pane listings reconcile what they touch.
- [Eviction makes a re-expanded branch read again] → Only collapsed, invisible branches are evicted, least recently used first.
- [The desktop has no approved visual reference for a tree column] → Desktop work starts with a reference mockup approved by the user before implementation (task 6.1).
- [`Ctrl+Shift+F8` and `Alt+F10` may not reach every terminal] → All tree commands are in the Commands palette; in-pane tree via `Ctrl+F8` works in common terminals; terminal alternates are an open question.
- [Links with unreported target kind are missing from the tree] → Stated in the user guide; they still appear in the pane.

## Platform limits

- Windows: junctions and directory symlinks appear when the local provider reports them as directory links; reparse points it reports otherwise do not.
- SFTP: links appear only when the listing reports their target type; servers that do not are shown without link folders.
- Archives: only archives the pane has opened; nested archives behave the same.
- OS-mounted shares get the network deadline budget through the existing Location classification.

## Desktop drive (task 6.4) — platforms

- **Covered: Windows / WebView2**, driven over CDP on 2026-12-05 (`apps/helm-desktop/frontend/e2e/folder-tree-webview2.mjs`, debug build, isolated second instance): 11 of 11 steps passed — layout cycle 0 → 1 → 2 → 0 columns with paths, tabs, cursors and selections unchanged; shared tree follows the active pane; `Right` expands; `Enter` opens in the followed pane and `Shift+Enter` in the other; `Alt+F10` temporary tree takes focus, `Enter` opens and closes it; `Ctrl+F8` in-pane tree with its `Enter` target, `Tab` to the other pane and back refocuses the tree, `Ctrl+F8` returns the same listing, cursor and marks. Screenshot review led to one fix: closed, unread folders no longer show a "Not loaded" badge (F01 shows only the chevron); the final review then asked for the state to stay distinct, so unread rows have a muted chevron and a screen-reader and cursor-detail "Not loaded" description.
- **Not covered: Linux / WebKitGTK** — `e2e/folder-tree.spec.ts` exists and is listed by `npm run test:e2e:list`, but was not run: Linux runs need WSL, which was not requested for this change. **macOS** — no test host.

## Open Questions

- Should `Tab` include a visible tree panel in its focus cycle, as TC can be configured to, or stay pane-to-pane only (this change keeps pane-to-pane)?
- Should a delayed "follow tree cursor" option exist (navigate after the cursor rests), as Directory Opus and some TC users expect?
- Should the terminal keymap variant add a single-key alternate for `tree.focus` / `tree.pane_toggle`, and which?
- Should tree width persist across restarts as a presentation setting (deferred here)?
- The settings CLI does not yet offer `--json` and `--dry-run` (`docs/settings-ux.md` quick check). This change needs them for `ui.folder_tree`; task 1.3 adds them to `settings get/set` if the general follow-up has not landed. Confirm that scope.
