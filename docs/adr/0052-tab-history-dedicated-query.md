# 0052. Tab history via dedicated Query::TabHistory

- **Status**: Accepted
- **Date**: 2026-08-03
- **Area**: helm-api / helm-core
- **Related**: openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/, ADR-0002, ADR-0010

## Context

Per-tab directory history already exists in core, but stacks were not on
`TabSnapshot`. The desktop history overlay needs bounded back/forward path
lists without inventing paths in the frontend. Embedding history on every
workspace snapshot would grow a frequent payload for a rarely opened UI.

## Decision

Expose active-tab directory history through a dedicated, workspace-scoped
`Query::TabHistory` returning bounded `back` / `forward` `VPathRepr` lists
(paths only — no listings). Fail with typed `NoWorkspace` when closed.
Snapshot-guard the shape and regenerate frontend types. History pick
navigates via the existing navigate-to-path command path.

## Alternatives considered

- **Embed stacks on every `TabSnapshot` / `Workspace` snapshot** — rejected:
  history depth is small but snapshots are frequent (ADR-0002 budget
  posture); overlay open is rare.
- **Frontend-only history mirror** — rejected: second source of truth;
  violates ADR-0017 and breaks P2.

## Consequences

### Positive
- Overlay stays thin; CLI can `query tab-history` for the same stacks.
- Workspace snapshot stays lean.

### Negative
- A second query round-trip when opening history (acceptable for modal UI).

### Neutral
- Named-tab addressing can extend the query later; MVP returns the active
  tab of the active pane.

## References

- Archive: `openspec/changes/archive/2026-08-03-phase-2b-ii-overlays/`
- Spec: `frontend-api` — Tab history stacks are queryable
