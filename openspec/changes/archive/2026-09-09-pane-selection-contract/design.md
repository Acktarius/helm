## Context

The native audit's first, second, third, fourth and sixth findings concern the selection contract. Core owns marks and cursor, while the desktop renders bounded windows; the footer currently totals mounted rows and the checkbox is an inert span. Existing selection epoch guards, hidden filtered marks, and position-keyed row recycling remain constraints.

## Goals / Non-Goals

**Goals:** accurate totals, independently useful checkboxes, predictable context targets, keyboard ranges and an ordinary arrow pointer.

**Non-Goals:** switching plain clicks to Explorer-style selection, transfer confirmation, completion reconciliation, or adding per-file metadata probes on hover.

## Decisions

1. Core returns a separate bounded selection summary: selected count, hidden selected count, known bytes, and count of items whose size is unknown. Do not put listing totals into `PaneChrome`, whose existing contract excludes them. Count files from loaded core metadata and directories only from valid cached directory totals; an unknown size is not zero. Maintain aggregates or revision-keyed caches in Rust: initial selection work can visit selected entries, but repeated viewport queries must not rescan the selection or export its IDs.
2. A checkbox is a real accessible control reflecting core marks. A checkbox click toggles exactly that row and places the cursor there, irrespective of selection modifiers; stop row activation propagation, including double-click activation. Keep keyboard focus on the pane's current row after pointer toggles and expose checked state/name through the row's accessible control. Plain row clicks still move only the cursor; Ctrl-click toggles; existing pointer range commands remain core-owned. This retains Commander behavior while giving the checkbox a distinct purpose.
3. Store the keyboard range anchor and the range session's baseline in core. Shift movement extends or contracts an inclusive visible-order range from the original anchor, preserving hidden filtered marks. Ctrl+Shift adds to the pre-gesture selection. Plain cursor movement, a pointer selection gesture, or view-order/filter/session changes end the range session. Clamp boundaries, use the reported viewport page size, and skip flagged synthetic parent entries. A frontend range anchor was rejected because recycled rows and asynchronous listings invalidate it.
4. Right-click a marked row: preserve marks, place cursor, and show selected count including hidden marks. Right-click an unmarked row: replace the entire selection with that one selectable item, including clearing hidden marks. A core command resolves row index/source identity/generation atomically before opening the menu. Menu action scope is captured and validated; changes while the menu is open close/refuse it rather than acting on a newer set. Context-menu keyboard invocation uses the current row and the same rules. Transfer preflight remains owned by `copy-move-dialog`.
5. Use `cursor: default`, `user-select: none` and WebKit's supported prefixed equivalent on normal rows. Inputs and text viewers retain native selection and editing cursors. Hover remains passive; do not introduce a second highlighted row.

## Risks / Trade-offs

- Large selections → assert aggregate/cache work counts and bounded payloads at 10,000 entries; keep all scans in Rust.
- Clearing hidden marks on unmarked right-click changes behavior → show a single-item menu target and test disk outcomes.
- Shared API and keymap consumers → update CLI, desktop, TUI, command inventory and snapshots together.
- Synthetic parent row integration → use the explicit flag from `pane-parent-entry`, never a filename comparison; the parent receives navigation-only context actions and cannot be marked.

## Migration Plan

Land core tests and contracts, consumers, then native acceptance as one coherent change. This is the first batch; operation reconciliation and background mouse actions depend on it. Keep the public schema update explicit; if rolled back, revert the whole command/consumer change together. No persistent user-data migration is planned.

## Open Questions

None blocking proposal readiness. During implementation, inspect the existing native checkbox/input driver before deciding whether any new harness infrastructure is needed; follow the repository's approval rule if it is.

## Deferred

- **Synthetic parent flag on `Row` (`pane-parent-entry`).** Range skip, context prepare (`parent_only`), and selection-summary walks already call `is_synthetic_parent(name, is_parent)` and pass `None`, which falls back to basename `".."`. `Row` still has no explicit flag; this change must not invent one. When `pane-parent-entry` lands, switch those three sites from `None` to `Some(row.is_parent)` (or the equivalent field). Do not merge or rebase this change onto `pane-parent-entry`.
