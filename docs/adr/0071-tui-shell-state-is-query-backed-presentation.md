# 0071. TUI shell state is query-backed presentation

- **Status**: Accepted
- **Date**: 2026-08-13
- **Area**: Terminal frontend / shell state
- **Related**: openspec/changes/archive/2026-08-13-v2-c-tui-shell-foundation/, ADR-0017, ADR-0020, ADR-0027, ADR-0051, ADR-0057

## Context

The terminal frontend now has long-lived interaction state for live filtering,
responsive layouts, queue progress, job controls, errors, and conflicts. If
that state becomes a second copy of listings or operation state, missed events
and later frontend work will make the TUI disagree with core. The shell also
needs focused input ownership without introducing a generic widget framework.

## Decision

Keep `helm-tui` shell state strictly presentational. Explicit `UiMode` values
own focus, input text, selection ids, and scroll offsets; core commands and
bounded queries remain authoritative for filters, rows, jobs, progress,
conflicts, and errors. Events are invalidation hints: batch them, query current
job state once per affected id, query visible errors only when needed, and do
not refresh listings solely for job events.

Terminal-specific entry points remain registered commands resolved through the
layered keymap. The terminal variant may add bindings such as F2, while the
base map stays unchanged and the user layer can replace or mask them. Layout,
theme projection, and queue aggregation live in small pure support modules;
`App` coordinates them without becoming a second domain layer.

## Alternatives considered

- **Store frontend-owned filtered rows and job state** — rejected because
  missed events would leave stale authoritative copies and weaken the shared
  frontend boundary.
- **Interpret detailed event payloads as state** — rejected because current
  state must remain recoverable by query after event loss or coalescing.
- **Intercept terminal keys locally** — rejected because it bypasses composed
  keymaps and user overrides.
- **Build a generic overlay framework first** — rejected because the known
  modes need clear input ownership, not speculative abstraction.
- **Chosen: explicit presentational modes over commands and bounded queries** —
  preserves one product state model while giving the TUI a clear extension
  seam.

## Consequences

### Positive

- Desktop, CLI, and TUI continue to observe the same core-owned state.
- Missed or coalesced events are repaired by querying current state.
- Terminal bindings remain data-driven and user-overridable.
- Pure layout, theme, and aggregation rules are easy to test without a terminal.

### Negative

- Some interactions require a command followed by a query instead of a local
  state change.
- `App` must carefully enforce mode input ownership and bounded refresh rules.

### Neutral

- Viewer, search, and connection modes may use the same coordinator seam, but
  their state shapes are decided by later changes.
- The TUI remains in-process as established by ADR-0027.

## References

- Archive: `openspec/changes/archive/2026-08-13-v2-c-tui-shell-foundation/`
- Canonical TUI requirements: `openspec/specs/helm-tui/spec.md`
- Canonical keymap requirements: `openspec/specs/keymap/spec.md`
- Canonical command requirements: `openspec/specs/command-registry/spec.md`
