# 0106. Core owns the whole-selection contract

- **Status**: Accepted; context-menu row targeting amended by [ADR-0172](0172-context-menus-target-a-row-without-changing-marks.md) (a right-click no longer replaces the marks)
- **Date**: 2026-09-10
- **Area**: Selection model / frontend API / file panel
- **Related**: ADR-0010; ADR-0017; ADR-0070; ADR-0088; ADR-0102; `openspec/changes/archive/2026-09-09-pane-selection-contract/`; `openspec/specs/selection-model/spec.md`; `openspec/specs/frontend-api/spec.md`; `openspec/specs/file-panel/spec.md`; `openspec/specs/keymap/spec.md`

## Context

The desktop holds a bounded listing window, not the full selection. Totalling
mounted rows, storing a Shift-range anchor in recycled DOM, or treating a
right-click as “whatever the panel currently thinks is marked” all lie once
the user scrolls, filters, or clicks an unmarked file. That collides with P1
(data-heavy paths stay in Rust) and P2 (helm-cli must see the same facts).

## Decision

Core is the only owner of marks, range sessions, and context-action scope.

- Whole-selection facts cross as a bounded per-tab summary (`selected_count`,
  `hidden_selected_count`, `known_bytes`, `unknown_size_count`, `revision`).
  Repeat queries use a revision-keyed cache. The payload never lists IDs or
  names. `PaneChrome` still excludes listing totals.
- Keyboard Shift ranges keep their anchor and baseline in the tab. Page steps
  take the reported viewport size. Frontends must not invent a DOM range
  anchor.
- Context menus resolve through `select.context_prepare` / `select.context_validate`
  against source identity, generation, and selection revision. A marked row
  keeps the batch (including hidden marks); an unmarked row replaces the
  entire selection with that item. Transfer confirmation stays with
  `copy-move-dialog`.
- Desktop checkboxes are named controls that toggle exactly that row in core.
  The footer renders the summary query, not mounted-row arithmetic.

Synthetic parent rows are skipped via `is_synthetic_parent`. An explicit
`Row` parent flag is deferred to `pane-parent-entry`; this change must not
invent one.

## Alternatives considered

- **Sum the mounted window in the footer** — cheapest paint; reports 40 of
  10,000 and fails the native audit.
- **Keep a range anchor on recycled rows** — breaks when the listing window
  moves or generation changes.
- **Let the shell guess the context target from cursor and local marks** —
  right-click Copy can hit a different set than the clicked file.
- **Chosen** — core-owned summary, range session, and prepare/validate, with
  bounded API types shared by CLI, desktop, and TUI.

## Consequences

### Positive
- Footer, CLI, and Copy sources agree with disk without transferring the
  selected set to the frontend.
- Shift navigation and right-click targeting survive scroll, filter, and
  hidden marks.

### Negative
- `select.all` can still mark basename `".."` until `pane-parent-entry`
  lands. Summaries, ranges, and context prepare skip it by name fallback.
- Select-all Copy disk proof is capped at 400 files in debug helm-cli (30s
  settle), not the 10,000-file summary.

### Neutral
- Native 10k e2e proves footer and window bounds, not 10k Copy. helm-cli
  owns the domain Copy loop.

## References

- Archive: `openspec/changes/archive/2026-09-09-pane-selection-contract/`
- Promoted specs: `openspec/specs/selection-model/spec.md`,
  `openspec/specs/frontend-api/spec.md`, `openspec/specs/file-panel/spec.md`,
  `openspec/specs/keymap/spec.md`
- Native audit: `docs/reports/pane-audit-2026-09-09/`
