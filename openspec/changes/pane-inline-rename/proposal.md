## Why

The existing blank rename dialog makes users retype the current filename and separates editing from the affected item. Inline editing should preserve the filename, make extension handling clear and keep the renamed item focused.

Based on the [native pane audit](../../../docs/reports/pane-audit-2026-09-09/REPORT.md) and [implementation plan](../../../docs/reports/pane-audit-2026-09-09/PLAN.md). This is planned work, not a claim that the fixes have shipped.

## What Changes

- Use Shift+F6 and context-menu Rename to edit one current/captured item inline with the stem selected.
- Enter saves once; Escape cancels; editing shortcuts cannot trigger file actions.
- Keep drafts and errors attached to a validated target across refresh and virtualization, and prevent implicit overwrite.
- Keep multi-file rename in its existing preview dialog and retain queued operations and Undo.

## Capabilities

### New Capabilities

- `inline-rename`: Single-item edit lifecycle, filename selection, target validation, errors and focus.

### Modified Capabilities

- `desktop-shell`: Rename command intent opens the inline editor through the existing command gateway.

## Impact

Desktop filename cell/input and command interception, core rename intent validation, existing queued rename and global Undo, CLI regression coverage and affected shared API snapshots. Depends on `pane-operation-reconciliation` for post-rename focus; integrate `pane-item-activation` to prove Enter cannot launch while editing. No F2 rebinding or batch-rename redesign.
