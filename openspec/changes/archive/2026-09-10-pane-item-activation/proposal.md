## Why

Double-click currently enters folders but does nothing on ordinary files. The user expects it to open an associated application or launch a runnable executable, with the same behavior on Enter.

Based on the [native pane audit](../../../docs/reports/pane-audit-2026-09-09/REPORT.md) and [implementation plan](../../../docs/reports/pane-audit-2026-09-09/PLAN.md). This is planned work, not a claim that the fixes have shipped.

## What Changes

- Add one core activation command for the clicked/current item: folders and archives navigate, files open, runnable applications launch.
- Keep activation independent of marked batch-operation sources and preserve unrelated marks for OS handoffs.
- Route launching through the platform boundary with exact path arguments and useful typed failures.
- Retain navigation-only commands, special-view behavior, F3 View and F4 Edit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `system-open`: Shared item activation and explicit platform execution dispatch.
- `file-panel`: Mouse double-click activation through a validated target.
- `keymap`: Enter dispatches item activation while navigation-only bindings remain available.

## Impact

Core command registry/dispatch, helm-platform launcher, desktop command gateway, CLI workspace execution and TUI Enter consumer. Existing schema guards cover command additions; no new listing enrichment or dependency planned. Can be built independently of selection reconciliation; integrate `pane-parent-entry` when present.

## Decision record

This change is recorded as ADR-0108 (`docs/adr/0108-pane-item-activation-is-file-activate.md`).
