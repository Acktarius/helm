## Why

Right-clicking an unmarked file marks it: `select.context_prepare` replaces every mark with the clicked row, restores the old marks only when the menu is dismissed, and leaves the row marked after any action. Users lose deliberate multi-file selections to a side glance and see marks they never made. Helm follows Total Commander by default (P3), where a right-click never changes the selection.

## What Changes

- **BREAKING (behavior):** a context menu no longer changes marks. A pointer menu on an unmarked row acts on that row alone; a pointer menu on a marked row acts on all marks; a keyboard menu (Shift+F10) acts on the marks, or on the cursor row when nothing is marked. Right-click on `..` leaves marks alone.
- The cursor still moves to the pointed row before the menu opens (unchanged).
- Core records the row target on the captured context scope instead of mutating the selection. While the scope is live, the shared chosen-set resolvers (file operations, captured dialog scopes, clipboard/Copy Path export and every other action-target resolver) treat that row as the whole chosen set. A dialog opened from the menu keeps the row it captured.
- `select.context_release` ends the scope; it no longer restores marks (nothing was replaced). The desktop releases the scope after an action as well as on dismiss.
- The replace-and-restore machinery in core is removed.
- `ContextScope.count` reports the action's size: 1 for a row target, the mark count otherwise.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `selection-model`: "Context selection matches the pointed target" is rewritten to the Total Commander rule (marks never change; unmarked pointer target acts alone; keyboard acts on marks).
- `frontend-api`: the **Context release** contract no longer restores replaced marks; it ends the scope and its row target.
- `desktop-playwright`: the real-webview suite proves that right-clicking an unmarked row while other rows are marked targets only that row and leaves the marks shown.

## Impact

- `crates/helm-core`: `workspace/selection.rs` (prepare/release), `workspace/tab.rs` (`CapturedContextScope`), `workspace/commands.rs` (`chosen_paths`, `capture_chosen_scope`, `chosen_paths_captured`), `workspace/interchange.rs` (export), and other action-target readers of `selection()`.
- `crates/helm-api`: `ContextScope` shape unchanged; command doc text and registry/schema snapshots updated where wording changes.
- `apps/helm-desktop/frontend`: context-menu orchestration releases the scope after actions; unit tests and the Playwright context-menu spec.
- `apps/helm-cli`: product-loop tests around `select.context_prepare` (`selection_context.rs`, `selection_product_loop.rs`, `pane_mouse_actions_product.rs`) updated to the new rule.
- `apps/helm-tui`: decodes `ContextScope` only; behavior follows core.
- Docs: `docs/running-helm.md` / desktop docs where the right-click rule is described.

## Decision record

This change is recorded as ADR-0172 (docs/adr/0172-context-menus-target-a-row-without-changing-marks.md).
