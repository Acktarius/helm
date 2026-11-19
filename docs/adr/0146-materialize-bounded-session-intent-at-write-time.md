# 0146. Materialize bounded session intent at write time

- **Status**: Accepted
- **Date**: 2026-11-19
- **Area**: helm-core session capture and restore
- **Related**: openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/, ADR-0054, ADR-0143, ADR-0144

## Context

Resolving every marked basename on each cursor command rebuilt a large session
repeatedly. A 135k-file choice produced a 14.5 MB session. Debouncing the write
alone did not remove the capture cost or the thread-per-command burst.

## Decision

Record coherent bounded session intent on input, and materialize names on the
save worker or explicit query/flush. Persist at most 1,000 selected basenames per
tab. Above that bound persist no marks, while leaving the live selection intact.
Validate deferred reads against enumeration epochs and insert stamps. Use one
worker per active debounce burst and serialize explicit flush against older
pending writes. Keep the existing session format.

Amend ADR-0054: a missing restored cursor falls back to the directory's own first
available row when reading settles. A fallback directory also uses its own
initial-row rule, and never adopts a remembered name from another directory.
Basename persistence and saved-directory confinement remain required.

## Alternatives considered

- Persist every mark: rejected because normal input then scales with the entire choice.
- Save the first 1,000 names: rejected because restart would restore an arbitrary partial choice.
- Debounce only storage I/O: rejected because synchronous name capture remains expensive.

## Consequences

### Positive

- Large live choices do not inflate input capture or saved session size.
- Deferred snapshots reject recycled slots and cannot overwrite a newer flush.

### Negative

- Selections above the bound do not survive restart.

### Neutral

- Cursor, routes, view options and history still persist; live marks remain unlimited.

## References

- [Archived change](../../openspec/changes/archive/2026-11-19-cursor-keyboard-and-selection-flow/proposal.md)
- [Native and headless evidence](../reports/ux-audit-2026-11-18-phase4/README.md)
