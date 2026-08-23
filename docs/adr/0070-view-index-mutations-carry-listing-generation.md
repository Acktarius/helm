# 0070. View-index mutations carry listing generation

- **Status**: Accepted
- **Date**: 2026-08-12
- **Area**: Frontend API / listing identity
- **Related**: openspec/changes/archive/2026-08-12-v2-b-in-app-drag-drop/, ADR-0002, ADR-0010, ADR-0011, ADR-0068

## Context

A rendered view index is meaningful only for the listing generation that
produced it. During a long interaction such as drag and drop, sorting, filtering,
watch updates, or enumeration can reorder the listing while leaving the old
index in range. Resolving that stale index would silently target another entry.
Tab identity checks alone cannot detect this within-tab reorder.

## Decision

When a command uses a rendered view index after an asynchronous interaction, it
must carry the listing generation observed with that index. Core compares the
expected generation and resolves the index to its entry while holding the same
listing-table lock; a mismatch returns a typed error with expected and actual
generations and leaves state unchanged. Listing window queries must likewise
publish rows and generation from one coherent lock scope.

`cursor.to` carries this as an optional, transport-neutral `generation` field so
existing synchronous index-only callers remain compatible. New delayed
view-index mutation paths must supply it. Multi-command desktop operations also
remain inside the single gateway required by ADR-0068; the generation check does
not replace tab identity or command-order checks.

## Alternatives considered

- **Reject only out-of-range indexes** — rejected because a reorder can keep the
  index valid while changing the entry it names.
- **Send a display name or reconstructed path** — rejected because display names
  are not provider-safe identity and would move filesystem meaning into the
  renderer.
- **Add a drag-specific transfer command** — rejected because it would duplicate
  existing chosen-set, destination, and copy/move policy.
- **Chosen: optional generation precondition on the general index command** —
  preserves compatibility while making delayed index use fail safely.

## Consequences

### Positive

- A stale but still in-range index cannot redirect a mutation to another entry.
- The rule is transport-neutral and reusable by later frontends and interactions.
- Typed mismatch errors distinguish stale presentation from an invalid index.

### Negative

- Listing mutations and generation publication must share one synchronization
  boundary, increasing the care required when adding table writers.
- Delayed index-based callers must retain and send the rendered generation.

### Neutral

- Existing callers that omit `generation` keep their index-only behavior.
- Tab identity and gateway ordering remain separate required checks.

## References

- Archive: `openspec/changes/archive/2026-08-12-v2-b-in-app-drag-drop/`
- Canonical API requirement: `openspec/specs/frontend-api/spec.md`
- Canonical shell requirement: `openspec/specs/desktop-shell/spec.md`
- Canonical panel requirement: `openspec/specs/file-panel/spec.md`
