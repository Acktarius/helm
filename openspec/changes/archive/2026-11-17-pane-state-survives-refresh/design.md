## Context

- `crates/helm-core/src/session.rs`:
  - `apply_watch_batch` folds events per name and re-stats `Created`/`Modified` names. On `NotFound` it calls `rescan()`.
  - `rescan()` enumerates a fresh `ListingTable`, carries sort, filter and `show_hidden` over to it, swaps it in with `*table = fresh`, and increments `enumeration_epoch`. That is the only place the epoch moves.
- `crates/helm-core/src/workspace/tab.rs`: `sync_enumeration_epoch` and `adopt_epoch_of` clear selection and keyboard range when the epoch moves, and rebind only the cursor by basename.
- `crates/helm-vfs/src/local.rs`: `handle_notify_event` → `emit_for_paths` → `child_vpath` forwards every child path. `list_with_liveness` hides staging names with `is_staging_name`, and `resolve` refuses them, which is why `metadata` answers `NotFound`.

## Decisions

### 1. Reconcile in place instead of remapping ids

Considered: keep the fresh table and give tabs an old-id → new-id map for one epoch step. Rejected for two reasons:

- It keeps two id spaces alive.
- Every consumer that compares epochs (size jobs, transfer captures, find, reconcile restore) would need the map.

Reconciling in place means a rescan behaves like one large patch batch. Every consumer already handles patch batches correctly: ids of survivors are stable, removed ids are refused because the slot is free and its stamp changes on reuse.

### 2. Same name, different object

A survivor keeps its id unless one of these holds:

- both sides carry an object identity and they differ;
- the directory flag changed.

In that case the slot is freed and a new entry is pushed, which also mints a new stamp. A file replaced under the same name by a different file must not inherit the old file's id: a rename draft or undo capture holding that id would otherwise address the wrong object.

Directory sizes computed by `select.toggle_size` (`size_cached`) are kept for surviving directories. A rescan reports no recursive size.

### 3. `NotFound` on re-stat removes the name

Folding keeps only the last event per name. If the last event is `Created`/`Modified` but the path is already gone, a `Deleted` event either already folded away or is still on its way. Removing the name is correct either way. If the path comes back, its `Created` event re-inserts it.

### 4. Drop staging names in the watcher, not in core

The provider owns its naming scheme (ADR-0014). Core must not learn the prefix. `emit_for_paths` skips any child whose file name `is_staging_name`. A two-path rename event still splits into its two halves, so the staging half is dropped and the final name arrives as `Created`.

## Risks

- **Reconcile cost.** One pass to build a name → id map, plus one view rebuild. This is the same order as the old fresh-table build, and rescans become rare once staging events are gone.
- **Dormant epoch code.** Nothing moves the epoch any more, but the guards stay correct. A follow-up can remove `enumeration_epoch` and the reconciliation in `tab.rs`. That is about 300 lines plus tests, kept out of this change so the behaviour change reviews on its own.
  - Until then, the 21 unit tests that guard that code reach their precondition through a test-only switch. `session::use_superseding_rescans_on_this_thread` makes sessions opened on the test's thread rescan the old way: replace the table and move the epoch.
  - The switch is compiled out of product builds. The follow-up deletes it together with the guards.
- **A weaker "no rescan happened" signal.** `apps/helm-cli/tests/pane_operation_reconciliation.rs` (around line 1120) proves a rename produced no rescan by checking that a bystander mark survived. A rescan now keeps marks too, so that test still passes but no longer tells the two apart. The follow-up should assert on a rescan count instead.
