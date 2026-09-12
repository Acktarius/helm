## Why

Blank-space clicks currently provide no folder actions, dropping onto a child directory actually targets the pane root, and resizing can hide the current row. These gaps make otherwise working pane navigation unpredictable.

Based on the [native pane audit](../../../docs/reports/pane-audit-2026-09-09/REPORT.md) and [implementation plan](../../../docs/reports/pane-audit-2026-09-09/PLAN.md). This is planned work, not a claim that the fixes have shipped.

## What Changes

- Define blank left-click and folder context-menu behavior, including empty panes.
- Resolve and highlight hovered child directories as drag destinations; use the pane directory over blank space or ordinary files.
- Keep Copy/Shift-Move feedback and native external import/export semantics consistent with the actual destination.
- Keep the current row visible after resize and calculate Page Up/Down from the updated viewport.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Background clicks, child-folder drops, accurate drag feedback and viewport anchoring.
- `file-interchange`: External drop destination resolution for hovered child folders.
- `frontend-api`: `select.clear`, typed folder context scope, folder Properties route, and optional captured destinations on `file.copy`/`file.move` and `FileDestination`.
- `desktop-discoverability`: Folder-scoped background context menu.
- `file-information`: Folder Properties targets the captured folder, not the chosen set.
- `helm-cli-ls`: `query destination <pane> [<row>]` captures a row identity for scripted child-directory transfers.

## Impact

Desktop hit-testing, folder context menu, viewport/window requests and native drag adapter, plus core destination validation and CLI disk-outcome tests. Depends on `pane-selection-contract` for clearing marks and context scope. Integrate synthetic parent rows with `pane-parent-entry`; same-pane internal transfers and spring-loaded folder opening remain out of scope.

## Decision record

This change is recorded as ADR-0110 (docs/adr/0110-pointer-scopes-cross-as-validated-captures.md) and ADR-0111 (docs/adr/0111-os-input-proofs-use-real-x-input.md).
