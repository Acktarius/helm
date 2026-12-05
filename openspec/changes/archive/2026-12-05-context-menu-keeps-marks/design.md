## Context

`select.context_prepare` (`crates/helm-core/src/workspace/selection.rs`, `prepare_context_target`) implements the Explorer model: on an unmarked row it moves the cursor there and replaces the whole selection with that row, stashing the old marks on the captured `CapturedContextScope` (`replaced_selection`, `tab.rs`). `select.context_release` restores them only when the menu closes without an action. Every menu action is an ordinary command that acts on "the marks, else the cursor row", so the replacement is what makes the menu target the clicked row today.

Action targets are resolved in a handful of places, all reading the tab's `selection()`:

- `Workspace::chosen_paths` (`commands.rs`) — immediate file operations.
- `capture_chosen_scope` / `chosen_paths_captured` (`commands.rs`) and `Session::resolve_captured_chosen*` (`session.rs`) — dialog-backed actions capture a `ChosenSource::Directory` when they open and resolve it on confirm. `cursor_token: Some` already means "the cursor row, not the marks"; the resolver refuses a capture with a cursor token when it is handed non-empty ids.
- The file export in `interchange.rs` — clipboard Cut/Copy/Paste offer, Copy Path, Copy Names, drag, Properties — prefers marks, else `fallback_index`, else cursor.
- Other `selection()` readers that pick targets: `transfer.rs` (captured transfers), `file_diff.rs` (compare two marked files), `find.rs` (search in marked), `navigation.rs`, `tab.rs` (captured identities), and `selection.rs` helpers. Reconciliation (`reconcile.rs`) and session persistence read marks as marks, not as targets, and are unaffected.

## Goals / Non-Goals

**Goals:**
- A context menu never changes marks (pointer, keyboard, `..`).
- A pointer menu on an unmarked row acts on that row alone, including through dialogs that confirm after the menu closed.
- Keyboard Shift+F10 acts on the marks when any exist.
- One rule in core, so CLI, TUI and desktop agree (P2).

**Non-Goals:**
- Find-results mode row menus (prepare keeps refusing there).
- The hotlist overlay's own row menu.
- Any new visual cue for the right-clicked row.

## Decisions

**D1 — Row target on the context scope, not in the selection.** `CapturedContextScope` gains `target: Option<EntryId>`. Prepare with an `index` on an unmarked content row sets it; prepare without an index (keyboard), on a marked row, or on `..` leaves it `None`. Prepare never writes the selection. Rejected alternatives: emptying the marks while the menu is open and restoring them afterwards (marks flicker, and restoring bumps the selection revision so an open dialog refuses its own capture); an explicit "only this row" argument on every command (touches many signatures and the public API, and a forgotten command silently acts on the marks).

**D2 — One "action selection" accessor.** The file tab gets a single accessor that returns the ids an action should use: the marks, or an empty set while a live row target exists. Live means: the scope's token is the tab's current scope, generation, source, epoch and selection revision are unchanged, and the cursor is still on the target. Because every resolver already falls back to the cursor when the set is empty, and prepare put the cursor on the target, the row becomes the whole chosen set without touching any command. Target-resolving readers listed in Context switch from `selection()` to this accessor; mark-as-mark readers keep `selection()`.

**D3 — Captures pin the row.** A capture taken while the target is live records the cursor-only form (`cursor_token: Some`), because the accessor reported no marks. `chosen_paths_captured` (and any other captured resolver) passes empty ids when the capture has a cursor token; the selection-revision check already proves the marks did not change since capture, so the capture still means "the cursor row". This keeps a Copy/Move/Delete/Pack/Properties dialog on the right-clicked row after the menu closes and the scope is released.

**D4 — Release ends the scope.** `select.context_release` validates the token and clears the scope; it no longer restores anything. The replace-and-restore helpers (`replaced_selection`, `remember_context_replaced`, `take_unchanged_context_replaced`, `take_context_replaced`) are deleted. The desktop calls release on dismiss and after routing an action (after the action's own capture), so a later F5 acts on the marks again.

**D5 — Scope count.** `ContextScope.count` is 1 with a row target, otherwise the mark count (or 1 for the cursor row when nothing is marked). The `ContextScope` shape is unchanged.

## Risks / Trade-offs

- [A target reader missed in the audit acts on the marks from a row menu] → every desktop roster action gets a core or CLI test from an unmarked-row menu with other marks present; the audit list in Context is a starting point, not a whitelist.
- [An action whose dialog reads the chosen set at confirm without a capture] → D3 only protects captured paths; the audit task checks each dialog-backed roster action and adds a capture where one is missing.
- [Desktop releases before an action captured its target] → release runs after the route promise settles; a unit test pins the order.
- [Behavior change surprises Explorer-trained users] → accepted product decision (P3); the menu header names the single target.

## Migration Plan

No data migration. Session files do not persist context scopes. Rollback is a revert of the change.

## Open Questions

None.
