## Why

The native audit found that 10,000 selected files were reported as only the mounted window, checkbox clicks did not toggle marks, and right-click Copy could affect a different set than the clicked file. Shift-navigation also failed to select ranges and ordinary rows exposed an editing cursor.

Based on the [native pane audit](../../../docs/reports/pane-audit-2026-09-09/REPORT.md) and [implementation plan](../../../docs/reports/pane-audit-2026-09-09/PLAN.md). This is planned work, not a claim that the fixes have shipped.

## What Changes

- Return exact whole-selection summaries from core without fetching a full listing into the frontend.
- Make checkboxes accessible selection toggles while retaining Commander plain-click cursor behavior.
- Add anchored Shift navigation and explicit right-click action targeting, including hidden marks.
- Use the arrow cursor and suppress browser text selection on ordinary rows.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `selection-model`: Whole-selection summaries, keyboard anchors and context-action target selection.
- `file-panel`: Interactive checkboxes, truthful totals and non-editable row pointer behavior.
- `keymap`: Default Shift navigation range bindings.
- `frontend-api`: Bounded selection summary and coherent selection/action intent data.

## Impact

Core selection, command dispatch, API snapshots, CLI queries/commands, desktop rows/footer/context menu and affected TUI bindings. No new dependency is planned. Coordinate synthetic-row exclusions with `pane-parent-entry`; transfer confirmation remains in `copy-move-dialog`.

## Decision record

This change is recorded as ADR-0106 (`docs/adr/0106-core-owns-whole-selection-contract.md`).
