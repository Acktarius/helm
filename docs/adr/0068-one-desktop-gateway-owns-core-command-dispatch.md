# 0068. One desktop gateway owns core command dispatch

- **Status**: Accepted
- **Date**: 2026-08-12
- **Area**: Desktop shell / command ordering
- **Related**: openspec/changes/archive/2026-08-12-v2-b-live-pane-chrome/, ADR-0010

## Context

Desktop actions often target the active tab, while tab activation, pane switches,
navigation, overlays, and keyboard commands can change that context. Separate
component-level dispatch paths allowed a context-changing command to interleave
between activation and a later sort, filter, or navigation mutation, redirecting
the mutation to the wrong tab.

## Decision

All desktop product `Command` and registered `Execute` dispatches must pass
through one workspace-scoped `CoreCommandGateway`. A normal command occupies one
exclusive queue unit. An action addressed to an opaque tab occupies one atomic
unit covering activation, confirmed refresh, cancellation, mutation, and the
chrome/window refetch. Queries and non-command shell calls may remain outside
the gateway. A checked source inventory and bridge-boundary audit must reject
new bypasses and unrecorded addressed call sites.

Per-pane sequence tokens may coalesce input and reject stale presentation, but
they are not a substitute for gateway ordering and must not be treated as the
mutation-safety boundary.

## Alternatives considered

- **Let each component dispatch directly** — rejected because unrelated context
  changers can interleave with multi-step active-tab mutations.
- **Add new tab-addressed mutation commands** — rejected because it expands the
  shared command contract when ordered composition already solves the desktop
  race.
- **Use per-pane latest-intent tokens alone** — rejected because they can discard
  stale rendering but cannot stop another command from changing core context.
- **Chosen: one exclusive workspace gateway** — gives every shipped command one
  ordering boundary and keeps addressed sequences indivisible.

## Consequences

### Positive

- Sort, filter, breadcrumb, and location actions cannot be redirected by a
  concurrent tab or pane context change.
- The complete desktop command surface has one auditable dispatch boundary.
- Existing core commands and transport-neutral APIs remain unchanged.

### Negative

- Long commands serialize later desktop commands behind the same queue.
- Every new desktop command call site must update the exact inventory.

### Neutral

- Read-only queries remain outside the exclusion boundary.
- Pane tokens still serve input coalescing and stale-presentation rejection.

## References

- Archive: openspec/changes/archive/2026-08-12-v2-b-live-pane-chrome/
- Canonical shell requirement: openspec/specs/desktop-shell/spec.md
- Canonical panel requirement: openspec/specs/file-panel/spec.md
