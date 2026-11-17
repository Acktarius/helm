## Why

The 2026-11-17 UX audit ([report](../../../docs/reports/ux-audit-2026-11-17.md), findings T1, T2, T4) copied 135,311 files into the folder shown in a pane. About once a second:

- every mark the user had made in that pane disappeared (Insert, Space, Shift+arrows, Ctrl+click);
- after paging down, the cursor jumped back to `..` and the list scrolled to the top;
- the whole folder was re-read and re-sorted on the watch thread, holding the table lock that every key press also needs.

The cause is a chain of three behaviours:

1. Helm's own copy writes `.helm-staging.*` files beside the destination and renames them into place. The local watcher forwards events for those names.
2. `LocalProvider::metadata` refuses staging names with `NotFound`, and the watch loop escalates a `NotFound` on a `Created`/`Modified` event to a full `Rescan`.
3. A `Rescan` builds a new table, so every entry gets a new `EntryId` and the enumeration epoch moves. Tabs then clear their selection (selection-model spec, "Rescan clears selection") and rebind only the cursor by name. A relative cursor move read before that reconciliation sees no cursor and lands on index 0, the parent entry.

Total Commander keeps marks and the cursor through a re-read. Users expect the same, so a re-read must not cost them their selection.

## What Changes

- **The local watcher does not report provider-internal staging names.** Events for `.helm-staging.*` paths are dropped at the provider, the same way `list` already hides them (ADR-0014). Rename events that move a staging file onto its final name still report the final name as `Created`.
- **A vanished path is a removal, not a rescan.** When the watch loop re-stats a `Created`/`Modified` name and the provider answers `NotFound`, that name is removed from the listing. The batch's other events still apply.
- **A `Rescan` reconciles the table in place by name** instead of replacing it:
  - an entry whose name is still present keeps its `EntryId`, with size, time, flags and object identity refreshed;
  - an entry whose name is still present but is now a different object (object identity known on both sides and different, or file/directory kind changed) gets a new id;
  - names that are gone are removed and new names are inserted;
  - the view is rebuilt once.

  The enumeration epoch no longer moves on a rescan. Selection and cursor therefore survive a rescan for every entry that still exists, exactly as they survive in-place patches.
- Specs `listing-engine`, `selection-model`, `workspace-session` and `local-provider` are updated: the "rescan reassigns every id / clears selection" exception is removed.

## Capabilities

### Modified Capabilities

- `listing-engine`: a rescan reconciles by name and keeps surviving ids. A `NotFound` re-stat removes the name.
- `selection-model`: selection and cursor reset on navigation only; a rescan keeps them for surviving entries.
- `workspace-session`: a rescan through a live tab keeps that tab's selection for surviving entries.
- `local-provider`: watch streams do not report the provider's staging names.
- `command-registry`: file commands after a rescan act on the entries chosen before it, instead of refusing them as superseded.
- `selection-model` (keyboard ranges): a rescan no longer ends a Shift+arrow range.

## Impact

- **Crates:**
  - `helm-vfs`: watcher filter in `local.rs`.
  - `helm-core`: `ListingTable::reconcile` in `listing.rs`, plus `rescan` and `apply_watch_batch` in `session.rs`.
- **Unchanged:** the enumeration-epoch machinery in `workspace/tab.rs` stays as a guard. Nothing advances the epoch after this change, so it becomes dormant. Removing it is a separate clean-up (see design.md).
- **Not affected:** API shapes, keymap and frontends.
- **Tests:** rescan tests that asserted id reassignment or selection clearing are rewritten to assert the new contract.
- **Docs:** the audit report records the fix.

## Non-goals

- Keeping the id of an entry whose `Modified` event re-stats it. That path still removes and re-inserts. It is a separate, smaller change to the patch path.
- Removing the dormant epoch machinery.
- Faster patching of very large `Deleted` batches (finding T4's per-event linear scans).

## Decision record

This change is recorded as [ADR-0140](../../../../docs/adr/0140-a-rescan-reconciles-the-listing-in-place.md), which amends ADR-0011.
