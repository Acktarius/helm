## Why

Every pane in the approved workspace reference draws a `..` row with an up-arrow
as the first entry of a non-root directory, and the shipped product has none.
Going up a level today needs the toolbar's Up button, `nav.parent`'s chord, or
Backspace — all of which work, but none of which is where a file-manager user
looks. The row is the one navigation affordance the reference has and the
product does not.

It cannot be added in the frontend. The pane renders a bounded, virtualized
window over core-owned rows, and a row is activated by its index into that
window (`onRowActivate(entry().index)`), with cursor and selection decorated by
the session layer above the listing table. A row the frontend invents would sit
outside that indexing and diverge from the model ADR-0002 pins — it could be
clicked but never cursored to, and every count, offset and selection operation
would need a special case at the boundary rather than in one place.

So the parent entry belongs in core, emitted as a real row that the pane renders
like any other, and excluded from the things it must never join.

## What Changes

- The listing view emits a parent entry as the first row of any directory that
  has a parent, pinned to position 0 regardless of the active sort key and
  direction.
- The wire `Row` gains a flag marking that entry, so the pane can draw the
  up-arrow glyph, suppress the size/ext/mtime columns and skip the checkbox
  without matching on the name `".."`.
- Activating the entry — Enter, double-click, or the same route any row uses —
  navigates to the parent directory, the same operation `nav.parent` already
  performs.
- The entry is excluded from selection (including select-all and range
  selection), from the item and size totals the pane footer reports, from
  file-operation targets, and from find results.
- The quick filter does not remove it: it is navigation, not content.
- The cursor may rest on it, so keyboard navigation reaches it the same way it
  reaches every other row.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `listing-engine`: the active view gains a pinned parent entry for non-root
  directories, ordered ahead of the sort and untouched by the filter, and stays
  selection-neutral like every other row it emits.
- `file-panel`: the pane renders the parent entry with the reference's up-arrow
  treatment, activates it as a navigation rather than a file operation, and
  keeps it out of selection, totals and operation targets.
- `frontend-api`: `Row` carries the flag that distinguishes the parent entry, so
  no consumer identifies it by name, and `WindowResult` reports whether its view
  leads with the entry, so the view length is known without counting it as
  content.
- `helm-tui`: the terminal pane renders and activates the entry the same way,
  and keeps it out of marks, totals and operation targets.
- `helm-cli-ls`: `ls` output stays content-only; workspace window queries
  report the entry with its flag.

## Impact

`helm-core`'s listing view and the workspace session layer that decorates
windows; the generated frontend API; `FilePanel` and the selection, cursor,
totals and drag-source paths that read its rows; `find-files`, which embeds
`WindowResult` and must not inherit the entry. Existing keybindings are
unchanged — `nav.parent` keeps its chord and the toolbar keeps its Up button;
this adds a second way to reach the same operation.

Raised by the user on 2026-09-08 while reviewing the shipped shell against
`design/workspace-refresh/daylight-workspace.png`, which draws the row in both
panes. Split out of `workspace-shell-redesign` deliberately: that change is
shell chrome and its specs say nothing about listing content, and this needs
core work rather than presentation.

## Decision record

This change is recorded as ADR-0129 (docs/adr/0129-core-view-emits-the-parent-entry-as-a-flagged-row.md).
