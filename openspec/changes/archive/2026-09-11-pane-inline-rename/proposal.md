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

## Decision record

This change is recorded as ADR-0109 (`docs/adr/0109-single-rename-is-one-captured-inline-edit-intent.md`). This change replaces `file.rename`'s public arg contract (dedicated
`RenameArgs` with optional captured identity), makes `Command::Execute
"file.rename"` answer `QueryResult::JobQueued`, puts an opaque per-object
`Row::entry_token` on the wire, and commits the desktop shell to owning one
draft against a core-validated captured intent. That is a boundary decision of
the same shape as ADR-0108 for `file.activate`, so it is recorded rather than
stamped non-architectural.
