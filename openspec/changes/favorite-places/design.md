## Context

See proposal.md for why this change exists. Three layers matter.

**Shipped today** (at commit `de2d9eac`):
- The hotlist is v1: name/path entries keyed by name (`workspace/hotlist.rs`) and a TOML store with `SCHEMA_VERSION = 1` (`hotlist_store.rs`).
- Sort, name filter and hidden visibility belong to a tab's `ListingSession` (`session.rs` `set_sort`/`set_filter`/`set_show_hidden`), not to the `Tab`.
- Every navigation goes through `navigate_file_tab` (`workspace/navigation.rs`). It opens a fresh session with `open_session`, and `FileTab::apply_navigation` swaps that session in. So each navigation starts at the listing engine's defaults: Name ascending, hidden entries off, no filter.
- Configured `[panel]` defaults are applied only when a tab is created (`apply_configured_panel_defaults`, from workspace construction and `new_tab`).
- Session restore reapplies the saved sort and hidden visibility, but not the filter (`session_persist.rs` `capture_tab`/restored-tab path).
- `TabSnapshot` and pane chrome report sort and filter. Hidden visibility is not on the wire; its effect shows in window rows.
- Cursor landings are `PendingCursor::{Name, FirstRow}`, resolved by `try_rebind_pending` once `session.is_complete()`. A landing is skipped if the user has already placed the cursor, and `apply_navigation` clears it.
- `PaneColumn::push_tab` appends a tab and activates it. There is no cap on tab count, and `tab.close` refuses to close a column's last tab. `route_generation` increases on every navigation.
- Ctrl+Z is global file-operation Undo (the command-registry requirement "Global file undo is registered").

**Added by 8b** (planned, not in main specs): stable IDs, one-level groups, aliases, quick-key slots, and a transactional v2 store with revisions, a v1 backup and bounds. 8b also adds typed targets (local route, or saved connection plus relative path), captured pane/tab activation modes, a same-folder no-op, pick-only resolution (8b task 5.6), shared connection and recovery reuse, and store-mutation Undo. 8b's v2 rejects unknown fields.

**Added by order 9:** the terminal Favorites picker and manager, built on 8b's contracts.

This change builds only on the 8b and order 9 requirements. It adds new requirements and modifies none of theirs. Everything is still navigation-only.

## Goals / Non-Goals

**Goals:**
- Pair, group-tab and preset activation go through 8b's shared activation path, with captured intent. This must behave the same in the CLI, desktop and TUI.
- Two-phase validation. Report each side and each entry separately.
- A lossless Undo open for place activations.
- No store version bump unless the file's contents require one.
- Zero added I/O on search. A newest-file landing does no I/O beyond the listing.

**Non-Goals:**
- Changing ordinary navigation's view carry-over rules. Today each navigation resets the view; that remains a separate decision.
- Persisting presets or receipts in the session store.
- Remembering a view per folder.
- Groups spanning both panes.
- Any new provider, dependency or global index.

## Decisions

### 1. A pair has fixed left and right sides; swap applies to one activation

A pair stores `left` and `right` targets. They open in those panes whichever pane invoked the pair. Open swapped exchanges them for one activation, and the manager's Swap sides edit changes the stored record. The picker row shows `Left ‹path› · Right ‹path›` before anything runs. That settles FAVORITES.md's old note that a pair must show both paths.

**Alternative considered: sides relative to the invoking pane.** Total Commander and Double Commander open the entry in the source (active) panel and the target in the other panel. This was rejected because one favorite would produce mirrored layouts depending on which pane has focus. A row could not truthfully state its outcome without knowing the focus, and 8b's rule is explicit captured targets.

`favorites-import-export` (F9) maps an imported second-pane entry to a pair: the source becomes `left`, the target becomes `right`, and the import report notes Open swapped for right-pane use.

### 2. By default a pair opens new tabs and reuses tabs in the same pane

New-tabs mode preserves both panes' existing tabs, cursors and marks. That follows the old note ("initially open new tabs in both panes and preserve existing tabs") and makes Undo lossless: closing the created tabs restores the prior state exactly.

Each side first looks for a tab in its own pane whose typed target matches, using 8b's logical identity, not display text. If it finds one, it activates that tab unchanged. So activating the same pair repeatedly does not keep adding tabs.

8b's rule is that an ordinary favorite opens in the requested tab even if another tab already shows it. That rule governs a navigation into one tab. Here the requested outcome is "a tab at X in this pane", and a duplicate tab never serves that better. Current-tabs mode is an explicit Open-menu action. It navigates both captured active tabs with history entries.

**Alternative considered: navigate the current tabs by default,** as Total Commander and Double Commander do. This was rejected because it discards both panes' selections, and Undo could only go Back, which does not restore marks.

### 3. Validate a pair before changing anything; open group entries independently

A pair is one place, so a half-opened pair is not what the user asked for. Pair activation first runs both sides' synchronous work:
- resolve targets
- run `open_session` for local sides, which performs today's metadata preflight and returns a started session
- check that saved connections exist and that targets are not unresolved
- check the captured tabs' generations

Only after both sides succeed does it install sessions or create tabs. If the second side fails, the first side's opened session is dropped, and dropping it cancels its enumeration through the existing `Drop` behavior. This extends today's "open first, mutate on success" ordering from one tab to two.

Remote sides are accepted into 8b's loading and recovery path. A remote failure happens asynchronously, so a remote side cannot take part in an all-or-nothing check. Its outcome is reported per side, and the side keeps its deep folder and preset intent for a retry.

A group is a set of independent places, so opening 9 of 10 entries is useful. Group entries are opened one at a time, in saved order. A failing entry is skipped and gets no empty tab, as 8b's new-tab rule requires.

**Alternative considered: all-or-nothing groups.** Rejected, because one stale entry would block the whole set.

**Alternative considered: best-effort pairs.** Rejected, because the result would be a one-sided layout the user did not request.

### 4. Open group as tabs is capped at 16 tabs per activation

Each opened tab starts an enumeration thread and a watch, and may start a connection attempt. A group can hold up to 10,000 records (8b's limit), so one click needs a bound.

The limit is 16 tabs per activation. A larger group fails with `GroupExceedsTabLimit { eligible, limit: 16 }` and no side effect, unless the caller passes explicit truncation acceptance. With acceptance, the first 16 eligible entries open, and the rest are reported only as a count, which keeps results bounded.

Pairs inside a group are skipped with reason `pair`, because they target both panes. New tabs are appended in saved order through `push_tab`. Afterwards, the tab for the first opened or reused entry is made active and focused.

Remote entries are grouped by saved-connection ID. The first entry in each group starts one attempt through 8b's coordinator, and the others wait on its outcome. That gives at most one attempt per connection per activation.

**Alternative considered: no cap,** as in Total Commander. Rejected under P1: unbounded threads and watchers from one keypress.

**Alternative considered: truncating silently.** Rejected, because it hides what happened.

### 5. A preset belongs to the activation and applies once to the arrival session

Activation passes an optional arrival view to the shared open path. After `open_session` succeeds, and after `apply_configured_panel_defaults` for a created tab, the preset's fields are applied through the same session setters that tab creation already uses. This happens before the tab is installed, so the first window already reflects the preset. The `newest-file` landing becomes a pending cursor (Decision 6).

Because view state lives on the session, the next navigation drops the preset with no extra code. That meets the "not sticky" contract. A regression test pins it: after leaving a preset folder, the next folder's view must equal what that same navigation produces without a preset. A future change that carries view state across navigation must carry the tab's view from before the preset, and this test will fail if it does not.

Arriving at the folder by Back, Forward, a typed path, a breadcrumb, parent navigation or Locations never applies a preset. Session restore uses the saved view under the existing session-store rules.

When an activation lands on a tab already at its target, whether through 8b's same-folder current tab or through a tab reused by a pair or group, a target with a preset has its preset applied in place: the setters run and the landing runs, with no new session, history entry or selection change. For example, jumping to Downloads' newest file while already in Downloads. A target without a preset keeps 8b's pure no-op.

For remote sides, the preset stays attached to the pending intent until the first successful session is installed in that unchanged tab, including a shared recovery retry. It is dropped if the user navigates the tab elsewhere or cancels.

**Alternative considered: folder-bound presets that apply on every entry.** Rejected, because every navigation would have to match against favorites, making favorites a hidden view policy.

**Alternative considered: presets that stay with the tab across navigation.** Rejected, because a carried filter would silently hide files in later folders just before a file operation.

### 6. The newest-file landing is a pending cursor resolved in one pass

A new `PendingCursor::NewestFile` variant is resolved in `try_rebind_pending` once the listing is complete. Under one listing-lock hold it walks the current view (after filter and hidden rules), skips folder entries and entries whose `mtime` is `None`, and keeps the greatest `mtime`, with the earlier view index winning ties. The result goes through `adopt_epoch_of` and `record_cursor`, so the landing obeys the same epoch-checked cursor rules as every other landing.

The landing is skipped when `cursor.is_some()`, meaning the user moved the cursor. `apply_navigation`, a failed listing or cancellation clears it. When nothing is eligible, the landing falls back to `FirstRow`. The landing makes zero provider calls and does O(n) comparisons, which tests count.

The walltime target is at most 30 ms for 100,000 entries, the same as the filter-keystroke budget. It is measured with `helm-cli bench`, not asserted in tests.

**Alternative considered: sorting by modification time to find the newest file.** Rejected, because it would change the user's sort as a side effect.

### 7. The store writes v3 only when the file contains places

A single in-memory model is serialized at the lowest version that can represent it. The document is v3 if any record has `kind = "pair"` or any target has a `view` table, and v2 otherwise. Reading accepts v1 (8b migration, which produces v2), v2 and v3.

The first v3 publish over a v2 file, inside 8b's transaction lock, first creates an exclusive backup `hotlist.toml.v2-backup` using the same create-new semantics as 8b's v1 backup. An existing backup is never overwritten, and backup failure aborts the publish. A transaction that removes the last pair and the last preset publishes v2 again.

Bounds:
- Filter: 1 to 256 UTF-8 bytes, no control characters.
- A pair counts as one of the 10,000 records.
- Each side is subject to the 64 KiB target limit.
- The file limit of 16 MiB is unchanged.

The exact TOML layout follows 8b's final v2 layout. In outline: a `kind` field whose absence means folder, `left` and `right` target tables for a pair, and an optional `view` table on each target.

**Alternative considered: optional fields inside v2.** Rejected. 8b's v2 rejects unknown fields, so an 8b build would report a v3-only file as malformed rather than as a newer version, and "v2" would stop naming one schema.

**Alternative considered: always writing v3 from an F3 build.** Rejected, because it breaks downgrade for users who never create a pair or preset.

### 8. Undo open is a bounded, per-effect, session-only receipt

The workspace keeps one receipt for the latest pair or group activation. The receipt holds:
- the invoking pane
- each pane's previously active tab ID
- each tab created, with its route generation at install
- each tab navigated in place, with its route generation after navigation

That is at most 2 + 16 tab records. The receipt is replaced by the next place activation and never persisted.

Undo open checks every effect separately. It closes a created tab only when the tab is unchanged and not the last tab in its column, using the existing close path. Closing removes navigation interest, which cancels any pending connection attempt that tab owns. It sends an in-place tab back through its own history, but only when that tab's generation is unchanged. It reactivates each pane's previous tab if that tab still exists. Everything else is reported as `changed` or `gone`.

Undo open is a separate command with no default binding. It is shown in outcome feedback and the palette.

**Alternative considered: per-tab Back alone.** Rejected, because created tabs have nothing to go back to, and up to 18 tabs across two panes would need manual cleanup.

**Alternative considered: folding this into Ctrl+Z.** Rejected, because global Undo is file-operation Undo with job semantics. Mixing navigation into it would make Ctrl+Z depend on hidden ordering. Single-folder activations get no receipt, because Back already reverts them.

### 9. Command and API shape extends 8b's IDs

`hotlist.add` gains pair capture from both panes' captured active tabs and their generations, and also accepts explicit pair targets. `hotlist.go` gains `pair_mode` (`new_tabs` by default, or `current_tabs`), `swap` and pick-only `side`. Passing these to a single-folder favorite is a typed argument error.

This change adds `hotlist.open_group` (group ID, captured pane, `accept_truncation`) and `hotlist.undo_open`. These names are tentative until task 1.3 freezes them with catalog snapshots. Presets are set through 8b's edit command with typed `view` fields.

Wire types add a record-kind enum, the per-target preset, per-side and per-entry outcome enums, and the receipt flag. They follow 8b's API version narrative, with snapshots, generated TypeScript, CLI JSON records carrying `kind`, and exhaustive TUI matches. No default global binding is added.

### 10. Sibling seams

- `favorites-as-destinations` (F1) uses pick-only with an explicit `side`. Presets are ignored for destinations.
- `favorites-quick-access` (F2) lists pairs like any favorite, activates them by default, and shows no preset editing.
- `favorite-dynamic-targets` (F6) may later resolve a pair side like any target. `favorite-durable-identity` (F7) excludes pair sides from its first scope. In both cases pair and preset semantics stay as defined here.
- `favorites-import-export` (F9) handles pair mapping (Decision 1). The TC import path remains owned by F9.

## Risks / Trade-offs

- [A v3 file blocks rolling back to an 8b build] → v3 is written only when places exist, the v2 backup is exclusive, and both downgrade paths are documented. 8b rejects a v3 file with a typed unsupported-version error and preserves it.
- [Opening a group starts many listings and connections] → at most 16 tabs, one attempt per connection, typed truncation acceptance, and Undo open.
- [A preset filter hides files unexpectedly] → the filter shows in pane chrome and the filter field, Escape clears it, it ends on navigation, and it is not persisted across restart.
- [The newest-file landing waits on a slow remote listing] → it runs only after completion, never overrides a user-placed cursor, and is dropped on navigation or failure.
- [Reusing a tab surprises a user who expected a fresh one] → outcomes name reused tabs, the reused tab keeps its state, and current-tabs mode is available.
- [Applying a preset in place deviates from 8b's same-folder no-op] → this applies only to targets that have a preset, as an explicit refinement, and is covered by tests and docs.
- [8b's final schema, IDs or coordinator differ from the plan] → task 1 reconciles them first. The specs state behavior, not field names.
- [A later change carries view state across navigation and makes presets sticky] → Decision 5's regression test fails in that case.

## Migration Plan

1. After 8b and order 9 complete and sync, reconcile their final schema, command IDs, coordinator and TUI surfaces. Add failing regressions for pairs, group tabs, presets and v3 selection.
2. Ship the v3 read path together with the only-when-needed writer and the v2 backup. Test in fresh processes that a v2 file stays v2 through ordinary edits.
3. Implement core activation, presets, the landing and Undo open. Then the API and CLI loops, then desktop and TUI, then docs and examples.
4. Rollback to an 8b build: if the file is v2 (no places), nothing is needed. If it is v3, either remove pairs and presets with the F3 build (CLI or manager) so the next write is v2, or restore `hotlist.toml.v2-backup` explicitly and lose later edits. Never downgrade automatically.
5. The session store is unchanged, because presets and receipts are not persisted.

## Open Questions

- Exact command IDs, argument names and the v3 TOML layout. These are frozen in task 1.3 against 8b's final v2 layout and do not change behavior.
- The terminal presentation of the truncation confirmation (modal or inline). Order 9's dialog family decides this during TUI work.

## Verification

**Core and store tests:**
- pair and preset round trip
- the version chosen for writing (v2 or v3), backup creation and backup failure
- downgrading to v2
- bounds, and invalid sides and fields
- two-phase pair validation, with no connection attempt on failure
- group order, reuse, the 16 cap and truncation acceptance
- skipped entries with no empty tabs
- connection coalescing, counted as attempts per connection
- preset arrival, including the first window reflecting it
- the not-sticky regression and the reapply-in-place rule
- restore not reapplying a preset
- the newest-file landing: ties, folders excluded, mtime `None`, a user-moved cursor, failure or cancellation, and counted comparisons
- Undo open per effect: changed, gone and last-tab cases
- file Undo untouched
- pick-only side resolution
- zero provider calls on warm search

**CLI loops** (`helm-cli workspace --hotlist-store`): assert `query-api "Workspace"` tab strips with sort and filter, window rows (hidden entries and filter), `query cursor`, `query hotlist` records with `kind`, and v2 or v3 file headers across fresh processes.

**Native desktop acceptance and TUI PTY acceptance:** assert domain state, including destination listings, unchanged prior tabs and marks, and the landing cursor.

**Bench:** measure the newest-file walltime at 100,000 entries without changing existing P1 gates.
