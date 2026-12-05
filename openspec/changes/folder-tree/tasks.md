## 1. Core tree store and loading

- [x] 1.1 Add the `folder_tree` module to `helm-core`: store keyed by serving mount and `VPath`, `Shared`/`Side`/`Tab` views, node states, folder-only filtering of listing sessions (directory links only when the listing reports the target kind), created on first visible view and absent otherwise; verify with `FakeVfs` counting tests for "expanding reads exactly one folder", "two views share one read", "tree off does no tree work" and "files and unresolved links are not nodes" (`cargo test -p helm-core`).
- [x] 1.2 Add the load scheduler (4 per workspace, 2 per mount, cursor expand/reload before reveal before the rest), cancellation on collapse and on reveal change, and `listing-deadlines` phases; verify with the stepped test clock and scripted delays that a collapsed stalled load frees its slot with no error, concurrency never exceeds the bounds, and a pane listing lands identical batches with four stalled tree loads.
- [x] 1.3 Add the bounds: 10,000 children per node with `truncated` and omitted count, 100,000 nodes with LRU eviction of collapsed undisplayed branches off every reveal path, 256-row windows; verify with hostile fixtures (12,000 subfolders, deep and wide trees) counting retained nodes, not timing.
- [x] 1.4 Add roots and following: breadcrumb-rooted root from the cached Location registry, reveal of root plus missing strict ancestors only, cursor to the followed folder, hidden ancestors shown, archive node on the reveal path through the existing mount, `no_folder_tree` for catalogue routes, `unavailable` for gone mounts and dropped connections with no reconnect; verify with `FakeVfs`, the archive provider and fault injection.
- [x] 1.5 Add reconciliation without provider reads from completed pane listings and pane watch patches, stale marking and reload from job completions, and node removal on archive unmount; verify with scripted watch streams and job fixtures that the counting provider sees no tree list call for patched folders and that no list call reaches an unmounted archive.

## 2. Commands, keys and settings

- [x] 2.1 Register `tree.panel_cycle`, `tree.pane_toggle`, `tree.focus`, `tree.unfocus`, `tree.cursor`, `tree.expand`, `tree.collapse`, `tree.open` and `tree.reload` with view and node id or `path` arguments; implement tree focus that never changes the active pane, the temporary tree for `tree.focus` with layout `off`, refusal of `tree.pane_toggle` over Find results or Branch View, and typed refusal of file-operation commands in tree focus; verify with `cargo test -p helm-core`.
- [x] 2.2 Route `tree.open` through shared folder activation with `default`/`other` targets, leaving in-pane tree mode when its own tab navigates and closing the temporary tree; verify other-pane opens keep the source's path, selection and focus, a deleted local folder fails with no tab change, and a stale intent is refused.
- [x] 2.3 Bind `Ctrl+F8`, `Ctrl+Shift+F8` and `Alt+F10` in `default.toml` and add the tree-scope bindings as keymap data with fall-through to pane scope; leave `terminal.toml` and `vanilla-tc.toml` unchanged; update the default keymap and command registry snapshots; verify `cargo test -p helm-core` and the keymap snapshot tests.
- [x] 2.4 Add `[ui] folder_tree` (`off`/`shared`/`per_pane`, default `off`) with load validation naming the allowed values and the typed settings command used by `tree.panel_cycle`; make `helm-cli settings get/set ui.folder_tree` support `--json` and `--dry-run` (add both to `settings get/set` generally if the settings CLI follow-up from `docs/settings-ux.md` has not landed); verify round-trip, invalid value and dry-run tests in `cargo test -p helm-core` and `cargo test -p helm-cli`.

## 3. API

- [x] 3.1 Add `Query::FolderTree`, its result, row, view and node-state types, tree command arguments and `Event::FolderTreeChanged` to `helm-api`; publish tree events on the workspace bus; update every exhaustive consumer and the schema snapshot deliberately with a version note; verify `cargo test -p helm-api`.

## 4. Headless CLI and product loop

- [x] 4.1 Add `query tree <shared|left|right|tab:ID> [--offset N] [--len N]` printing `tree: <json>` and `wait-tree` to `helm-cli workspace`; verify with `cargo test -p helm-cli --lib` and a directive integration test.
- [x] 4.2 Product loop on a real temporary tree through `helm-cli workspace`: set the layout to `shared`; navigate left into `a/b/c` and assert the root and ancestors are expanded, `c` is collapsed with the cursor, and sibling folders report `not_loaded`; expand `a/x` by path, `wait-tree`, assert its children; open a node in the other pane and assert `query path right` changed while left's path and selection did not; enter a `.zip`, assert the archive node and its folders, go to the parent, assert the mount and its nodes are gone; toggle the in-pane tree and back and assert the tab's cursor and selection. Remote unavailability stays covered by core fault-injection tests (no SFTP fixture in this loop). Record the e2e outcome in this change.
- [ ] 4.3 Add a tree scenario to `helm-cli bench` (expand a folder with 100,000 files and 2,000 subfolders; reveal a 12-level path) and assert the existing pane listing budget is unchanged with the shared tree visible; record numbers in `docs/benchmarks.md`; verify `helm-cli bench --check`.

## 5. TUI

- [x] 5.1 Render panel trees in `apps/helm-tui` only while each pane keeps 40 file-list columns, otherwise show the footer hint and draw `tree.focus` in the active pane; render in-pane tree mode at every usable size with ASCII state markers; list tree commands in the Commands palette; verify `cargo test -p helm-tui` with render tests at 160×40, 120×36, 80×24 and 60×20 and a no-color run.

## 6. Desktop

- [x] 6.1 Draw the tree column (shared, per pane, temporary, in-pane) as a reference in `design/workspace-refresh/` and get the user's approval before building it; verify the approval is recorded in the change.
- [x] 6.2 Regenerate desktop API types and build the tree component from `FolderTree` windows with the accessible tree pattern, state rendering, mouse and context actions through the command gateway, session-only column width and the in-pane tree indicator; verify Vitest tests, the contrast gate, the row-motion gate and `vite build`.
- [x] 6.3 Add the Settings row "Folder tree" with its three choices, explanation, a small layout preview, search entries (tree, sidebar, navigation pane, directory tree, `ui.folder_tree`), a palette toggle and Reset to default; verify Settings tests.
- [x] 6.4 Drive the desktop tree with Playwright on Linux (and CDP on Windows): cycle the layout, expand with `Right`, open with `Enter` and `Shift+Enter`, `Alt+F10` with layout off, `Ctrl+F8` and back; record platforms covered and not covered.

## 7. Docs and records

- [ ] 7.1 Update `docs/user-guide.md` (Folder tree: layouts, keys, what is read and when, staleness, platform limits), `docs/tc-migration.md` (`Ctrl+F8`, `Ctrl+Shift+F8`, `Alt+F10` and how each differs from TC), `docs/running-helm.md` (directives and examples), `docs/ARCHITECTURE.md` §7.1 rows, `docs/agent-settings-guide.md` ("Show a folder tree" request), the `docs/settings-ux.md` quick check, `docs/roadmap.md` §8 status and `docs/AGENT-INDEX.md`; verify links resolve and every command example was run.
- [ ] 7.2 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the non-soak workspace tests (`cargo test --workspace --exclude helm-cli`, then `cargo test -p helm-cli --lib` and the affected CLI targets); at archive, record an ADR for the store/view split and the no-watcher refresh policy.
