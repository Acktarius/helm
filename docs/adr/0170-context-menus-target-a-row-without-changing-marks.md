# 0170. Context menus target a row without changing marks

- **Status**: Accepted
- **Date**: 2026-12-05
- **Area**: Selection model / frontend API / desktop shell
- **Related**: [ADR-0106](0106-core-owns-whole-selection-contract.md) (amended: its "an unmarked row replaces the entire selection" rule), [ADR-0109](0109-single-rename-is-one-captured-inline-edit-intent.md), [ADR-0123](0123-core-owns-confirmed-transfer-intents.md), [archived change](../../openspec/changes/archive/2026-12-05-context-menu-keeps-marks/proposal.md)

## Context

ADR-0106 made core the owner of context-action scope and followed Explorer: a right-click on an unmarked row replaced every mark with that row and restored the old marks only if the menu was dismissed without an action. Users lost a careful selection just by opening a menu, and the Total Commander rule they expect (P3) is that a right-click never touches marks. Every menu action is an ordinary command that acts on "the marks, else the cursor row", so the menu still has to target the clicked row without the marks moving.

## Decision

A context menu never writes marks. The pointed row is a **target on the captured context scope**, not a selection.

- `select.context_prepare` with an `index` on an unmarked content row records `target: Some(row)` on `CapturedContextScope` and moves the cursor there. A marked row, a keyboard prepare (no index, Shift+F10), and the `..` row record no target: the menu acts on the marks, else the cursor row. A keyboard prepare with the cursor on `..` and marks present is an ordinary scope over the marks.
- File actions read **`FileTab::action_selection()`**, not `selection()`: the marks, or the empty set while a *live* row target exists (same token, generation, source, epoch and selection revision, cursor still on the target). Every resolver already falls back to the cursor, so the target becomes the whole chosen set with no per-command argument. Readers that treat marks as marks (reconcile, persistence, display, search in selected folders, range seeding) keep `selection()`.
- A capture taken while the target is live records the cursor-only form (`cursor_token: Some`), and captured resolvers pass empty ids for it, so a dialog opened from the menu keeps its row after the menu closes.
- `select.context_release` only ends the scope that holds the token, on whichever tab holds it (tokens are unique per process). It never restores anything. Moving the cursor off the row or changing marks also ends the target. The desktop releases after the routed action settles, on dismissal, and when a pane/tab change closes the menu; Copy, Move and Pack hold the scope until their dialog ends because they resolve against the live scope at submit.

## Alternatives considered

- **Keep the Explorer replace-and-restore rule (ADR-0106)** — rejected: marks are lost on any activated menu, and restoring bumps the selection revision so an open dialog refuses its own capture.
- **Empty the marks while the menu is open, restore afterwards** — rejected: marks flicker and the same revision problem remains.
- **An explicit "only this row" argument on every file command** — rejected: touches many signatures and the public API, and a forgotten command silently acts on the marks.
- **Chosen** — a row target on the scope plus one action-selection accessor; the public `ContextScope` shape is unchanged.

## Consequences

### Positive

- Right-click and Shift+F10 follow the Total Commander rule in every frontend; helm-cli, TUI and desktop share one core rule (P2).
- Marks, including filter-hidden marks, survive every menu.
- No API shape change; only doc text and two schema snapshots moved.

### Negative

- New code that resolves an action target must call `action_selection()`; calling `selection()` there would act on the marks from a row menu.
- Copy, Move and Pack keep the live scope while their dialog is open. Pinning their sources at prepare would let the target end when the menu closes (follow-up).
- Context tokens come from a process-wide counter, so a token value is not reproducible across workspaces in one process.

### Neutral

- Session files never persisted context scopes; no migration.

## References

- `openspec/specs/selection-model/spec.md` — "Context selection matches the pointed target".
- `openspec/specs/frontend-api/spec.md` — row context and context release.
- `openspec/specs/desktop-playwright/spec.md` — "Real WebKit proves right-click keeps marks".
- Windows acceptance: `openspec/changes/archive/2026-12-05-context-menu-keeps-marks/acceptance/right-click-keeps-marks.mjs`.
