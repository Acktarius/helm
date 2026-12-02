# 0160. Let Windows request consent for recycling

- **Status** Accepted
- **Date** 2026-12-02
- **Area** Windows Recycle Bin and operation failures
- **Related** [ADR-0025](0025-recoverable-delete-is-os-trash-via-platform.md)

## Context

The Windows trash wrapper suppressed the elevation prompt. Its generic batch failure hid which items Windows recycled and prompted Helm to retry individual files. Suggesting permanent deletion after a permission refusal gave users an action that needed the same permission.

## Decision

Use the Windows shell's file-operation interface inside the existing platform trash port. The shell can elevate the requested recycle operation with user consent. Record each item's shell result, veto permanent removal, and treat declined consent as terminal for that attempt. Reserve the permanent-delete hint for an explicitly unsupported trash facility.

## Consequences

The desktop, TUI and CLI share the Windows consent behavior. Recoverable deletion keeps the existing queue and restore contracts. Helm owns the Windows shell callbacks needed for per-item results.

[Archived OpenSpec change](../../openspec/changes/archive/2026-12-02-windows-recycle-consent/proposal.md)
