# viewer-dialog-redesign — design

## Context

`ViewerOverlay.tsx` renders a native `<dialog class="shell-overlay
viewer-overlay">`; `.shell-overlay` is the palette/hotlist shell
(`width: min(34rem, 92vw)`) and `.viewer-overlay__body` caps content at
60vh. Chrome is one hint line + flat buttons + Close. Guarded tests pin
testids (`viewer-meta/path/mode/stats/mode-*/wrap-toggle/close/scroller`)
and the single close path (Esc / re-F3 / Close → `closeShellDialog`).
`viewer.wrap_f3` shows the exact end-to-end pattern for a persisted viewer
preference.

## Goals / Non-Goals

**Goals:** large default; maximize/restore (button + Alt+Enter + header
double-click) persisted as `viewer.maximized_f3`; structured
header/toolbar/status chrome per the product register (earned familiarity,
tokens only, dense, state-rich controls); every existing behavior and test
hook preserved.

**Non-Goals:** separate OS window (TC Lister style), drag-resize, quick-view
pane changes, TUI, new viewer features.

## Decisions

- **Dedicated dialog sizing, CSS-only states.** `.viewer-overlay` overrides
  the shell shell: default `width: min(110rem, 96vw); height: 92vh;
  max-height: none`; a `viewer-overlay--maximized` class switches to
  `100vw/100vh/border-radius: 0`. The existing `chrome-entrance` animation
  stays (within the 200 ms budget); the maximize transition is a plain
  state swap (no layout animation — cheaper and calmer than animating
  size).
- **Maximize is a persisted preference, not window state.** New typed
  setting `viewer.maximized_f3: bool` (default false) cloned from
  `wrap_f3`: helm-core settings schema/parse/serialize + workspace
  `update_settings` + additive `UpdateSettings` wire field + helm-api
  snapshot regen + helm-cli settings field + frontend read-at-open /
  update-on-toggle. Frontend reads it in the same Settings query the wrap
  setup already performs.
- **Chrome structure** (all testids preserved, new ones added for new
  controls):
  - Header: Phosphor file glyph, filename (`--text-lg`, semibold),
    secondary truncated parent path; right side `viewer-maximize-toggle`
    (Phosphor corners-out/corners-in) and `viewer-close` (X icon button —
    keeps its testid, moves from footer to header; the footer Close row is
    removed). Double-click on the header toggles maximize; Alt+Enter
    likewise (handled in the dialog's onKeyDown; chords are suppressed
    while modal, so no keymap collision).
  - Toolbar: mode buttons become a segmented group (`viewer-mode-<id>`
    ids kept; selected segment uses the accent treatment already gated for
    buttons); `viewer-wrap-toggle` kept (text mode only);
    new `viewer-search-open` / `viewer-goto-open` buttons calling
    `controller.openSearch()` / `openGoto()` — same functions Ctrl+F/G hit.
  - Status bar: `viewer-meta` paragraph moves here with `viewer-path`
    (now the full path), `viewer-mode`, `viewer-stats` spans intact, laid
    out as separated segments; reuses gated text tokens on
    `--surface-sunken`.
- **Reuse gated color pairs.** Header/status use existing
  surface/text/border tokens; the segmented control reuses the primary
  button treatment. Goal: zero new contrast-gate entries; add pairs only
  if a genuinely new combination appears.

## Risks / Trade-offs

- Moving Close out of the footer changes one visual affordance tests may
  screenshot but testids stay stable; e2e specs assert behavior, not
  layout.
- Alt+Enter is unbound elsewhere in the shell today (verify in
  default.toml before shipping); header double-click can fight text
  selection — the header is non-selectable chrome, acceptable.
- `viewer.maximized_f3` write happens on toggle (like wrap), so a crash
  right after toggling still restores the chosen state next open.
