# 0129. The core view emits the parent entry as a flagged row

- **Status**: Accepted
- **Date**: 2026-11-03
- **Area**: core listing view / frontend API / desktop, TUI and CLI frontends
- **Related**: [pane-parent-entry archive](../../openspec/changes/archive/2026-11-03-pane-parent-entry/), [ADR-0002](0002-bounded-api-list-window.md), [ADR-0106](0106-core-owns-whole-selection-contract.md), [ADR-0108](0108-pane-item-activation-is-file-activate.md)

## Context

The approved workspace draws a `..` row with an up-arrow at the top of every
folder you can leave. Frontends render a bounded window over core-owned rows and
address rows by index (ADR-0002). Cursor, selection and activation are decided in
core (ADR-0106, ADR-0108). A row a frontend invented would sit outside that
indexing, so every count, offset and selection path would need a special case.
It would also be one missed check away from a data-loss bug: an F8 that treats
`..` as a selected directory. ADR-0106 explicitly deferred the row flag to this
change and accepted name-based `".."` guards until then.

## Decision

1. **Core's view produces the parent entry; the table never stores it.** The tab
   window splices a synthetic row at view index 0, ahead of the sort and outside
   the filter. It has no `EntryId` and no entry token, and it survives watch
   patches and `Rescan` because it is derived from the tab path, not from table
   contents. Find-results windows never carry it.
2. **The wire marks it explicitly.** `Row.is_parent` identifies it;
   `WindowResult.has_parent_entry` says the view leads with it. Both are
   `#[serde(default)]` and backward compatible. No consumer may identify the row
   by the name `..`; a stored entry literally named `..` is content.
3. **`total` counts content; every wire index is a view index.** The view length
   is `total + has_parent_entry`. Window offsets, `cursor_index`, `cursor.to`,
   toggle/range endpoints, reveal, drop and rename captures are view indices.
   Core converts view ↔ content in one place (`ViewShape`). Footers and
   `helm-cli ls` offsets count content.
4. **The row exists exactly when `nav.parent` would navigate somewhere.** One
   predicate (`parent_target_of`) answers both. It resolves through the mount
   table, and it is `Some` only for a listable parent: an archive root leads
   out of the archive, while a drive root with nothing mounted at `/` has none.
5. **It is navigation, never a target.** The cursor may rest on it, explicitly
   represented as `TabCursor::Parent` with no magic id. Activation is
   `nav.parent`. Entering a folder lands the cursor on it (Total Commander).
   Selection, ranges (anchored on the parent slot), totals, drag, export,
   clipboard and every file operation treat it as nothing chosen
   (`NothingChosen`).

## Alternatives considered

- **Frontend-drawn row.** Rejected: it cannot be reached by core's cursor or
  indexing, and every frontend would re-implement the exclusions.
- **A separate `Row` variant or sibling field.** Rejected: the window stays one
  homogeneous array, so virtualizers, cursor arithmetic and drag sources keep
  one row type.
- **Count the row in `total`.** Rejected: footers and `ls` must stay comparable
  to what the provider listed; the cost is one explicit conversion boundary.
- **Sort `..` to the top by name.** Rejected: descending or non-name sorts would
  move it; pinning is what the reference draws.
- **Keep name-based `".."` guards.** Rejected: the flag is the identity, and
  providers already refuse literal `..` path segments.

## Consequences

### Positive

- One place decides the row exists, and it cannot disagree with `nav.parent`.
- Exclusions are structural (no `EntryId`, parent cursor = nothing chosen), not
  per-command checks.
- Desktop, TUI and headless scripts share the same contract.

### Negative

- View and content indices differ by one in non-root folders, so every new
  index-carrying API must say which it uses and convert through `ViewShape`.
- Tests that list a non-root folder see `..` at index 0. Shifting many existing
  expectations was the one-time cost.

### Neutral

- `has_parent` is computed when a path is installed in a tab. A mount-table
  change under an open tab is reflected at the next navigation or refresh.

## References

- `openspec/specs/listing-engine/spec.md`, `frontend-api/spec.md`,
  `file-panel/spec.md`, `helm-tui/spec.md`, `helm-cli-ls/spec.md` (promoted
  requirements)
- `crates/helm-core/src/view_shape.rs`, `workspace/tab.rs`,
  `workspace/navigation.rs` (`parent_target_of`)
- Native evidence: `design/workspace-refresh/evidence/pane-parent-entry/native-coverage.md`
- Supersedes ADR-0106's interim name-based `".."` guards and its deferral of the
  `Row` parent flag.
