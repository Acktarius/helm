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
parent entry in `helm-cli ls` output (the TUI does render it; see Resolved
Question 8). Any change to how the listing table stores or sorts real entries.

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

## Resolved Questions

Answered by the user on 2026-11-02, before implementation (task 1.1).

8. **Who renders it.** Both interactive panes render the entry: the desktop
   `FilePanel` and the `helm-tui` pane. That gives Total Commander parity, and
   both read the same core view. `helm-cli ls` (and its `sort`/`filter`
   subcommands) keeps printing content only, so script output is unchanged; it
   filters by the flag, never by name. Headless workspace scripts that read a
   tab window (`query window` and similar) see the entry with its flag, exactly
   as the desktop does, because they exercise the same contract.

9. **What its cells show.** The Ext, Size and Modified cells are **empty**, as
   the daylight and night references draw them. They are not `—`, which is what a
   real directory with no computed size shows, so the two do not read alike. The
   TUI follows the same rule.

10. **How a consumer learns the view length.** Because `total` counts content
    only (Decision 5), `WindowResult` gains `has_parent_entry: bool`
    (`#[serde(default)]`, false). It is true when view index 0 is the pinned
    parent entry. The view length a virtualizer must size for is
    `total + has_parent_entry as u64`. Every other index on the wire (window
    `offset`, `cursor_index`, range endpoints, reveal targets) is a **view
    index**, counting the parent entry. This is not a sibling row: the rows
    stay one homogeneous `Row` array, and the flag only describes the view's
    shape. Core converts view index ↔ content index in one place.

11. **Where the cursor lands on entering a folder.** On the parent entry, as
    Total Commander does (user, 2026-11-02). The existing "first row" landing
    after entering a directory means view index 0, so in a non-root directory it
    is the parent entry, and in a root it is the first content row. Going up
    still lands on the directory just left (by name), unchanged.

12. **When the entry exists.** It exists exactly when `nav.parent` would
    navigate somewhere. One core predicate answers both, so the row can never
    disagree with the command it performs. The predicate resolves through the
    mount table and provider routes, not by matching path text. For example, an
    archive's root has a parent, the folder holding the archive, because
    `nav.parent` leaves the archive from there.
