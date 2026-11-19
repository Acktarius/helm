# 0145. List input feedback is bounded and core-authoritative

- **Status**: Accepted
- **Date**: 2026-11-19
- **Area**: helm-desktop input / shared core state
- **Related**: openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/, ADR-0054, ADR-0143, ADR-0144

## Context

Core owns listing order, cursor and marks, while IPC and rendering acknowledge
input asynchronously. Waiting makes clicks feel delayed; moving the full listing
or selection into JavaScript breaks P1. An old rendered cursor also opened Rename
on the previous row after a rapid click.

## Decision

Keep filename matching, cursor, selection and operation captures in core. Allow
only display previews over at most 128 rendered rows and 64 pending intents.
Reconcile acknowledgements in command order using core revisions; discard
feedback on refusal, source/view replacement or disposal. Share core range
baseline facts only for that window. Never use a preview or cached rendered
cursor to authorize an operation: capture action targets through the command
gateway using bounded core reads. Plain typing is the user-selected search
default; saved Ctrl+Alt/Off modes and explicit shortcuts retain their ownership.

## Alternatives considered

- Wait for every RPC before displaying input: rejected because ordinary interaction feels delayed.
- Copy the full chosen set into the frontend: rejected because cost grows with large selections and creates another authority.
- Bounded, reversible display prediction: chosen; core retains all domain decisions.

## Consequences

### Positive

- Immediate feedback costs no directory-sized frontend copy.
- Queued click-then-Rename uses the row confirmed by core.

### Negative

- Ordered acknowledgement and reset logic must be maintained and tested.

### Neutral

- A refused or superseded preview may revert; it creates no filesystem effect.

## References

- [Archived change](../../openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/proposal.md)
- [Native and headless evidence](../reports/ux-audit-2026-11-18-phase4/README.md)
