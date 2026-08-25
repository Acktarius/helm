# quick-view-focus-and-rich-preview — design

## Context

Quick view is a pane swap rendered through the shared `FilePreview` surface;
its scroller is deliberately not focusable, and the desktop-viewer spec
requires that it never steal the keyboard (Down must keep moving the panel
cursor). Key routing is one global keydown handler that eagerly
preventDefaults nav keys before feeding the core keymap. Syntax spans are
computed core-side per text window (7 extensions, Keyword/Comment/String);
document formats hit the binary heuristic and render as hex. There is no
"open with system app" command; `file.edit` (F4) spawns the configured
editor detached.

## Goals / Non-Goals

**Goals:** TC-style clickable focused quick view with keyboard scrolling and
clean exits; wider window-local highlighting plus a `Number` kind; a
document info card with a working "Open in system viewer" action; all
drivable by the existing test harnesses.

**Non-Goals:** rendered Markdown mode, PDF/pdf.js embedding, CSV alignment
(roadmap R3, syntect/tree-sitter decision); TUI presentation changes; any
new frontend dependency; changes to core active-pane or quick-view session
semantics.

## Decisions

- **Focus is DOM focus, routed around — not core state.** The quick-view
  `FilePreview` becomes focusable; a click anywhere in the quick-view pane
  focuses the scroller and applies the existing active-pane visual
  treatment to the quick-view chrome (no new color pairs). `routeKeyDown`
  gains one early check: when the event target sits inside the quick-view
  preview, nav keys (arrows, PgUp/PgDn, Home/End, Space) skip the eager
  preventDefault and the keymap feed so native scrolling handles them; Esc
  and Tab are swallowed and return DOM focus to the active pane rows
  (`focusPaneRows`), without dispatching `panel.switch`. Clicking a file
  panel row already routes `panel.switch` via the pointer plan and moves
  DOM focus naturally. Rejected: core-owned focus state (core has no reason
  to know), and explicit scroll commands (duplicates native scrolling).
- **Document detection is an additive answer field, not a new mode.**
  `ViewResult` (both `Query::View` and `Query::QuickView`) gains
  `document_kind: Option<String>` (stable identifiers: `pdf`, `word`,
  `excel`, `powerpoint`, `opendocument`, `epub`), computed from a curated
  extension list at session open. Mode resolution is unchanged (these files
  still auto-resolve to hex), so the configured-default-mode requirement is
  untouched; the desktop preview simply presents the card instead of hex
  rows when the kind is set and the mode was auto-resolved, and explicit
  `view.set_mode hex` still shows bytes.
- **`file.open_system`** lives beside `file.edit`: same LocalProvider-only
  rule, same detached spawn discipline, typed `ApiErrorKind` refusals
  (non-local path, spawn failure). Platform layer picks the opener
  (`xdg-open` on Linux, `open` on macOS, `cmd /C start` on Windows); tests
  fake the spawn the way external-editor tests do. Palette title: "Open
  With System Viewer"; no default keybinding (palette + card button).
- **Highlighting expansion stays in the window-local engine**: per-extension
  keyword/comment/string rules as today, plus a shared numeric-literal
  matcher emitting the new `Number` kind. Additive `ViewSyntaxKind::Number`
  on the wire; the API schema snapshot is regenerated deliberately; the
  frontend maps it to `file-preview__seg--number` styled by new
  `--syntax-number` tokens declared in both themes and added to the
  contrast gate list.

## Risks / Trade-offs

- The eager-preventDefault bypass must be scoped precisely to the focused
  preview, or panel navigation regresses — covered by vitest routing tests
  and a Playwright spec asserting both focused and unfocused behavior.
- Space as native scroll conflicts with nothing today (Space is a cursor
  binding only when the panel owns the keyboard), but the routing test must
  pin that.
- Document detection by extension can mislabel (a `.pdf` that is really
  text); the card shows detected type honestly and hex stays one
  `view.set_mode` away.
- `cmd /C start` quoting on Windows is easy to get wrong; the platform
  helper is unit-tested with paths containing spaces.
