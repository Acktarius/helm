# Proposal: first-class-file-preview

## Why

Ctrl+Q quick-view shows only the first 50 lines of a file — no scrolling, no
mode switch, no interaction — and its on/off state lives only in the desktop
shell, invisible to `helm-cli` and lost on restart (against P2 headless
parity). The F3 viewer pages with buttons instead of scrolling, and neither
surface renders the syntax spans core already computes. Both duplicate
presentation code over the same core `ViewerSession`.

## What Changes

- One shared, virtualized **FilePreview** component (desktop frontend) over
  `Query::View` / `Query::QuickView`: scrollbar represents the whole file,
  bounded windows fetched on scroll (single-flight with a trailing rerun,
  generation-guarded against stale responses, subscription-driven repaints —
  no manual ticks), syntax-span rendering, wrap toggle, selectable text,
  honest loading / unreadable / image-too-large / directory states.
- Quick-view becomes first-class: FilePreview mounted in the inactive pane;
  mouse wheel scrolls the preview while the keyboard stays with the active
  pane; cursor-follow is debounced (~120 ms) so held-key bursts stream clean
  previews instead of a query flood; a stale file's window never paints over
  a newer cursor target.
- Quick-view enablement moves into core `Workspace` state and persists in the
  session store — it survives restart and is togglable/observable from
  `helm-cli`.
- Core viewer windows report their **byte position** so both surfaces can
  show an honest position percentage over `file_size`.
- The F3 viewer swaps its paged list for the same FilePreview (search and
  goto-line stay a separate later change: `viewer-search-and-navigation`).

## Capabilities

### New Capabilities

_None — this change upgrades existing capabilities; the shared component is
an implementation vehicle, not a new behavioral contract._

### Modified Capabilities

- `quick-view`: enablement becomes core-owned Workspace state persisted in
  the session store (restart restores it; `helm-cli` can toggle and observe
  it); cursor tracking is debounced and stale-frame-free.
- `desktop-viewer`: both desktop surfaces (F3 window, Ctrl+Q pane) render a
  virtualized, scrollable, syntax-highlighted preview with wrap and honest
  position; the F3 paged buttons are replaced by scrolling.
- `internal-viewer`: text/hex window results additionally report the window's
  byte position so callers can compute position percentage.
- `session-store`: the persisted session schema gains the quick-view
  enablement flag.

## Impact

- `crates/helm-core`: viewer session window position; Workspace quick-view
  enablement + session persist/restore; `helm-api` schema additions
  (additive) with snapshot updates.
- `apps/helm-cli`: surface the new fields/commands for parity.
- `apps/helm-desktop/frontend`: new shared `FilePreview` component; rewrite
  `QuickViewPane` and `ViewerOverlay` presentation on top of it; shell
  quick-view state moves from local signals to core-derived state.
- Tests: core session/persistence tests, frontend unit tests, e2e for both
  surfaces (deep scroll, syntax spans, cursor-burst tracking, restart
  persistence), real-input XTEST scroll verification.
