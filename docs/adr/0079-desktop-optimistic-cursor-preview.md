# ADR-0079: Optimistic cursor preview in the desktop file panel

Date: 2026-08-22

## Status

Accepted

## Context

Holding an arrow key in the desktop panel moved the highlight in bursts,
not one row per press. The cause is architectural: the panel deliberately
keeps **no cursor state of its own** — the highlight is rendered from
`WindowResult.cursor_index`, core's authoritative answer (see the
`placeRows` doc and ADR-0011's aliasing rationale). Every relative cursor
step is therefore a full command round trip, and OS auto-repeat (~30
events/s) outruns those round trips. Responses land between painted frames
in bursts; each burst is correct, but the *motion* reads as jumpy.

Total Commander feels smooth because its UI owns the cursor locally and
syncs on its own terms.

## Decision

The desktop file panel renders an **optimistic cursor preview** for
relative steps (`cursor.up` / `cursor.down`):

- Dispatching a step shifts the displayed highlight immediately
  (`panel/cursorPreview.ts`), chained from the previously displayed index.
- The preview is **render sugar, never truth**:
  - every action (`Enter`, delete, selection, …) still resolves through
    core's authoritative cursor;
  - the first authoritative window that lands reconciles the preview —
    equal confirms it, anything else replaces it;
  - a listing identity change (tab, path, sort, filter, find) reconciles it
    through the same path — every such change lands an authoritative window;
  - it clamps to the listing bounds exactly like core clamps the cursor,
    so a confirmed step collapses the preview to nothing.
- The previewed row is revealed under the same minimum-movement,
  one-context-row margins as an authoritative reveal
  (`scrollTopToRevealCursor`), so held keys glide with the identical edge
  behavior single presses already had.
- The chord resolver exposes a synchronous `onWillExecute(id)` hook
  (invoked after chord resolution names a command, before its dispatch is
  awaited) as the only zero-latency seam; it receives no guarantee the
  dispatch succeeds, and a failed dispatch is simply reconciled away.

This partially reverses the earlier doctrine that the panel tracks no
cursor at all. What remains inviolate is the *truth* half of that doctrine:
the preview never feeds an action, a path resolution, or a persisted state,
so the ADR-0011 aliasing hazard cannot reach it. Chosen-set marks
(`confirmDelete.ts`) keep being taken before dispatch, unchanged.

## Consequences

- Held keys glide one row per press; per-step reveal semantics are
  unchanged (the e2e cursor-scroll-margin spec still governs landings).
- Under pathological latency (> repeat interval) the display can fall back
  to authoritative positions between bursts — the pre-change behavior.
  Local core makes this rare to invisible.
- The preview lives entirely inside the panel's render path; no command,
  query, or persisted shape changes, so `helm-api` is untouched.

## References

- `apps/helm-desktop/frontend/src/panel/cursorPreview.ts`
- `apps/helm-desktop/frontend/src/keys/resolver.ts` (`onWillExecute`)
- ADR-0011 (EntryId epoch discipline — why truth stays core-side)
