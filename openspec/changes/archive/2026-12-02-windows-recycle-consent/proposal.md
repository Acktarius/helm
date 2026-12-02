## Why

Helm suppressed Windows' elevation prompt for protected Recycle Bin targets. The resulting error exposed an extended-length path and suggested permanent deletion even for access denial.

## What Changes

Let Windows ask for consent during recycling. Record the outcome of each selected item and show ordinary Windows drive and share names in desktop labels and diagnostics.

## Impact

Affects the Windows trash backend used by desktop, TUI and CLI, the operation failure message, and path formatting in the desktop, terminal and CLI error displays.

## Decision record

[ADR-0160](../../../../docs/adr/0160-let-windows-request-consent-for-recycling.md) records the Windows recycle and consent policy.
