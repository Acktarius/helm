# 0043. Quick view is a second ViewerSession overlay; listings preserved

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-core / helm-cli / Phase 6 quick view
- **Related**: openspec/changes/archive/2026-08-02-phase-6-quick-view/,
  ADR-0042, MVP-PLAN Phase 6 slice 6c

## Context

ADR-0042 shipped a streaming F3 `ViewerSession` and deferred Ctrl+Q. Total
Commander quick view shows a live preview of the active cursor file in the
inactive pane without destroying that pane's directory listing. Reusing the
single F3 session field would collide with `view.open` / `view.close`.

## Decision

- **Separate overlay state:** `quick_view_enabled` plus an optional
  `quick_view_session: ViewerSession` beside the F3 `viewer_session`. Both
  may coexist; closing one does not clear the other.
- **Listings stay open:** toggling QV never destroys either pane's
  `ListingSession`. Frontends treat QV as presentation over the inactive
  side; restore is clearing the overlay.
- **Live sync:** while enabled, cursor landing (`land_cursor_at`), navigation
  (`navigate_tab`), and find-jump cursor placement call `sync_quick_view()` so
  the preview tracks the active cursor file (directories clear the session
  but leave the mode on).
- **Commands / keymap:** `view.quick_toggle` bound to `Ctrl+Q`. CLI product
  loop: `exec view.quick_toggle` + `query quick-view`.
- **Ship CLI/core;** desktop/TUI inactive-pane chrome remains deferred.

## Alternatives considered

- **Reuse F3 `viewer_session` for QV** — rejected: toggle/close collisions
  and wrong TC product model.
- **Replace inactive listing with a synthetic preview path** — rejected:
  destroys restore semantics and complicates navigation.
- **Pane presentation enum rewrite** — deferred: unnecessary for headless P2.

## Consequences

### Positive
- F3 and QV stay independent; ADR-0042 streaming contract is reused as-is.
- Restore listing is free (never destroyed).
- Navigation and cursor paths share one sync helper, avoiding stale previews.

### Negative
- Two ViewerSessions may be open at once (bounded buffers still apply).
- Missed mutation paths can stale the overlay — regression tests cover
  cursor, nav.parent, and toggle; new setters must call sync.

### Neutral
- Amends ADR-0042's informal "at most one session" to "at most one F3
  session"; QV is a second optional session.
- Desktop/TUI chrome still post-MVP.

## References

- Change: `openspec/changes/archive/2026-08-02-phase-6-quick-view/`
- Spec: `openspec/specs/quick-view/spec.md`
- Product loop: `openspec/changes/archive/2026-08-02-phase-6-quick-view/scripts/e2e-quick-view.sh`
- Docs: `docs/running-helm.md` § Quick view
