## Context

The pane is a bounded window over a columnar listing table. `query_window(offset,
len)` reads through the active sort/filter view and returns `WindowResult { rows,
total, generation, cursor_index }`. The table is deliberately unaware of
selection and cursor; the workspace session layer decorates windows with the
tab's state (`listing-engine` spec, "Windowed listing with stable order").

The frontend activates a row by its index into that window. `find-files` embeds
the same `WindowResult`. Any parent entry has to be correct in all three places
at once, which is why it goes in one layer rather than at the boundary.

## Goals / Non-Goals

**Goals.** A parent entry the pane renders and the keyboard reaches like any
other row; one place that decides it exists; no consumer matching on the literal
name `".."`.

**Non-Goals.** Changing `nav.parent`, its chord, or the toolbar's Up button. A
parent entry in `helm-cli-ls` or the TUI unless they ask for it. Any change to
how the listing table stores or sorts real entries.

## Decisions

1. **The entry is produced by the view, not the table.** The columnar table
   holds what the provider enumerated; the parent is not one of those things.
   Producing it in the view keeps `EntryId` stability, watch patching and
   `Rescan` semantics untouched — there is no id to invalidate, and a `Rescan`
   cannot reassign it.

2. **It is pinned at view index 0, ahead of the sort.** Not sorted to the top by
   a name trick: descending sort, a different sort key, or a natural-order rule
   would all move a `".."` string. Pinning is what the reference draws and what
   every file manager does.

3. **`Row` gains a boolean flag rather than a new variant.** A flag keeps the
   window a homogeneous array — the virtualizer, the drag source and the cursor
   arithmetic keep working on one row type. Consumers that must exclude it test
   the flag; nothing tests the name.

4. **The filter does not remove it.** Typing in the quick filter narrows
   content; leaving the directory is not content. Removing it would make the
   way out disappear exactly when a user has narrowed to nothing.

5. **Totals count content only.** The pane footer's "9 items" and the selected
   size stay comparable to what the provider reports. `total` in `WindowResult`
   therefore excludes the entry, which means offset arithmetic must account for
   it explicitly rather than inheriting it — the one place this decision costs
   something.

6. **It is never a target.** Not selectable, not in select-all or a range, not a
   drag source, not an operation target. Enumerated rather than assumed, because
   each of these is a separate code path and a missed one is a data-loss bug:
   an `F8` that treats `..` as a selected directory is the failure this decision
   exists to prevent.

7. **Find results never carry it.** `find-files` embeds `WindowResult` for hits.
   A hit is a path the walk found; the parent of the search root is not one.

## Risks / Trade-offs

- **Off-by-one between view index and content index.** Decision 5 makes them
  differ by one for non-root directories. Cursor restore, "keep the cursor in
  view", page up/down and reveal-after-rename all do index arithmetic. Mitigate
  by converting at one boundary and testing the conversion, not by adjusting
  each caller.
- **A missed exclusion path is destructive, not cosmetic.** Decision 6's list is
  the test list; each exclusion needs its own failing test before the fix.
- **Root detection is provider-specific.** "Has a parent" is not the same
  question on a local path, an archive, an SFTP root and a virtual provider.
  Getting it wrong shows a `..` that goes nowhere, or hides one that should be
  there. Answer it per provider through the existing VFS abstraction rather than
  by string-matching the path.
- **The TUI and CLI share core.** They read the same view. Either they render
  the entry too, or they filter it — decide explicitly rather than discovering
  it in their snapshot tests.

## Migration Plan

Additive: a new flag on `Row` defaulting false, and a view that emits one extra
row for non-root directories. No persisted state, no keymap change, no settings
migration. Rollback is removing the view's emission; nothing on disk records it.

## Open Questions

- Does the entry appear in `helm-cli-ls` and `helm-tui`, or is it a desktop pane
  affordance only? Decide before implementation; the answer changes whose
  snapshot tests move.
- What does the entry show in the Ext, Size and Modified columns? The reference
  draws them empty. Confirm empty rather than `—`, which is what a real
  directory with no computed size shows, so the two do not read alike.
