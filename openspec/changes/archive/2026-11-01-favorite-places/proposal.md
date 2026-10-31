## Why

After 8b, a favorite reaches one folder in one pane. Repeated two-pane work still takes several steps each time: set up a source and destination, open a group's folders one by one, then re-sort, filter or show hidden files and find the newest file. Double Commander and Total Commander users expect a saved second-pane target. FAVORITES.md's September 29 decisions already allow a group to open as tabs. This change adds these places without breaking the rules that favorites only navigate, that saved order never learns, and that everything works from `helm-cli`.

## What Changes

- Add roadmap item **F3** `favorite-places`. It starts after `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (order 9) are complete and synced. It needs no other dependency.
- Add a **pair** favorite kind with one fixed left target and one fixed right target. Each target uses 8b's typed target forms, local or saved connection plus relative path. Rows show both paths. By default a pair opens a new tab in each pane and leaves existing tabs untouched. A tab in the same pane that already shows that exact target is reused instead. Visible actions also open the pair in the current tabs, or with the sides swapped. Local validation covers both sides before either pane changes. Remote sides go through 8b's connection and recovery flow and report their outcome per side.
- Add **Open group as tabs** for one of 8b's one-level groups in the invoking pane. Entries open in saved order. One activation opens at most 16 tabs, and a larger group opens only after the caller explicitly accepts truncation. Tabs already open at the same target in that pane are reused. Each entry reports its own outcome. A saved connection gets at most one connection attempt per activation.
- Add optional **view presets** per target: sort column and direction, name filter, shown or hidden hidden files, and a cursor landing on the newest file. A preset applies once, when a favorite activation arrives. It never applies to other navigation into that folder, to history, or to session restore. It does not carry into the next folder, and no listing, metadata or network I/O is added.
- Add **Undo open** for the most recent pair or group activation. Undo closes the tabs the activation created, returns tabs it navigated in place, and restores the previously active tabs. Any tab the user has changed since is left alone and reported. Undo never touches files, and it is separate from global file Undo (Ctrl+Z).
- Store pairs and presets in schema **v3** of `hotlist.toml`. A file is written as v3 only when it contains a pair or preset; otherwise it stays v2, so 8b builds can still read it. The first v3 write keeps a recoverable v2 backup. Removing every pair and preset returns the file to v2 on its next write.
- Extend 8b's commands, queries, pick-only resolution, CLI grammar, desktop picker and manager, and the order-9 TUI picker for pairs, group tabs, presets and Undo open. Favorites still only navigate. No new global default binding is added.

## Capabilities

### New Capabilities

None. Every concern extends a capability that exists today or that 8b introduces.

### Modified Capabilities

- `hotlist-store`: pair records, per-target view presets, v3 written only when needed, v2 backup and downgrade, and field bounds.
- `folder-navigation` (introduced by 8b): pair activation, open group as tabs, same-pane reuse, per-side and per-entry outcomes, connection coalescing, Undo open, and pick-only resolution of a pair side.
- `workspace-session`: applying a preset once on arrival, landing on the newest file, no carry-over into the next folder, and no effect on session restore.
- `frontend-api`: typed shapes for pair and preset records, activation outcomes and the Undo receipt; versioned snapshots.
- `command-registry`: pair, group and Undo-open commands, their availability, and discoverability without new global chords.
- `desktop-overlays`: pair, group and preset rows and actions in the picker; Add both panes; pair and preset fields in the manager; outcome and Undo feedback.
- `helm-tui`: the terminal picker and manager show pairs, group tabs, presets and Undo open using shared contracts.

## Impact

- **Code:** `helm-core` (hotlist store v3 codec and migration, workspace favorite activation, tab creation and reuse, the listing-session view setters, a newest-file pending cursor, the Undo receipt), `helm-api` (record and outcome types, schema snapshots), `apps/helm-cli` (grammar and output for `query hotlist` and the new `exec` arguments), `apps/helm-desktop` (gateway, Favorites picker and manager, generated TypeScript), and `apps/helm-tui` (the order-9 picker and manager).
- **Docs and config:** `docs/user-guide.md`, `docs/running-helm.md`, `docs/tc-migration.md` (TC hotlist "target" entries map to pairs), `crates/helm-core/hotlist.toml.example` (v2 and v3 examples), the Keyboard Help and command catalog text, API snapshots, and `design/workspace-refresh/FAVORITES.md` roadmap status when archived.
- **Dependencies:** `workspace-favorites-navigation` (8b) and `workspace-tui-redesign` (9), both complete and synced. It reuses 8b's typed targets, groups, transaction lock, revision checks, activation modes and connection coordinator. No new crate or dependency is added (see docs/tech-stack.md).
- **Siblings:** `favorites-as-destinations` (F1) consumes pick-only pair-side resolution. `favorites-import-export` (F9) maps imported second-pane targets to pairs. `favorite-dynamic-targets` (F6) and `favorite-durable-identity` (F7) may later extend how pair sides resolve, but they do not change pair or preset semantics. F7 excludes pair sides from its first scope.
- **Planning product e2e:** `notApplicable`. These are planning artifacts only, and implementation is pending.

## Non-goals

- Folder-bound "always use this view here" memory, and presets that follow the user around.
- Presets for column widths, layout, or pane split.
- Pairs with more than two targets, workspace or session snapshots, and "open group" across both panes.
- Nested groups or tags.
- Commands, scripts or macros in entries.
- Changing how ordinary navigation keeps or resets sort, filter or hidden visibility.
- Using pairs as copy/move destinations (F1), `@alias` paths (F4), dynamic targets (F6) and imports (F9).

## Decision record

This change is recorded as [ADR-0126](../../../../docs/adr/0126-favorites-store-writes-the-lowest-schema-version-its-contents-need.md) (on-demand store versioning) and [ADR-0127](../../../../docs/adr/0127-place-activations-are-captured-two-phase-and-undoable.md) (place activation semantics), extending ADR-0119 and ADR-0120.
