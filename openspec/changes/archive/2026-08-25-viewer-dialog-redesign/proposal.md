# viewer-dialog-redesign

## Why

The F3 viewer reuses the command palette's dialog shell — 34rem wide, 60vh
body — so it opens as a cramped box that cannot be enlarged and whose
chrome is a single crowded hint line. For a file manager whose viewer is a
daily surface, it needs to be large, maximizable, and visually coherent
with the Night Helm Mk II identity.

## What Changes

- The viewer gets its own dialog chrome: large by default (≈96vw × 92vh),
  with a **maximize/restore** control (button, Alt+Enter, header
  double-click) that fills the window edge to edge.
- Redesigned layout: a header row (file glyph, filename, secondary
  directory path, maximize + close icon buttons), a toolbar row (segmented
  Auto/Text/Hex/Image mode control, Wrap toggle, Search and Go-to-line
  buttons surfacing the existing Ctrl+F / Ctrl+G), the preview filling the
  remaining space, and a status bar (position %, lines, encoding, size,
  resolved mode).
- The maximized preference persists as a new typed setting
  `viewer.maximized_f3` (default false), following `viewer.wrap_f3`
  end-to-end.
- All existing behavior, shortcuts, and test hooks are preserved; styling
  is tokens-only in both themes.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `desktop-viewer`: the F3 viewer window requirement gains the large
  default size, the maximize/restore control with its persistence, and the
  structured header/toolbar/status chrome.
- `settings-store`: the typed settings surface additionally carries
  `viewer.maximized_f3` (additive, defaulted, independently updatable).

## Impact

- **Rust:** `crates/helm-core` (settings schema/parse/serialize +
  UpdateSettings), `crates/helm-api` (additive wire field + schema
  snapshot regen), `apps/helm-cli` (settings field).
- **Frontend:** `overlays/ViewerOverlay.tsx` (new chrome), `styles`
  (dedicated viewer dialog CSS, tokens only), regenerated `generated/api.ts`,
  vitest + a new Playwright spec for size/maximize.
- **Gates:** vitest, `check:contrast`, `check:row-motion`, cargo tests
  (snapshot regenerated deliberately), fmt/clippy, Playwright suite.
- No new dependencies; TUI untouched.

No ADR — non-architectural change
