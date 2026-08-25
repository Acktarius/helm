# quick-view-focus-and-rich-preview

## Why

Quick view (Ctrl+Q) can only be scrolled with the mouse wheel — Total
Commander users expect to click the preview and drive it with
PageUp/PageDown/arrows. Rendering is also thin: highlighting covers 7
extensions with 3 token kinds, and document formats (pdf, docx, …) fall
through to a hex dump that helps nobody.

## What Changes

- Clicking the quick-view pane focuses it and shows it as selected; while
  focused, arrows/PageUp/PageDown/Home/End/Space scroll the preview.
  Clicking a file panel, Tab, or Esc returns the keyboard to the active
  panel. Unfocused behavior is unchanged (wheel scrolls, Down moves the
  panel cursor). Focus is frontend presentation state; core pane state is
  untouched.
- Syntax highlighting expands: 11 new extensions (c, h, cpp, hpp, go, java,
  rb, sh, yaml, html, css, xml, sql — window-local rules as today) and a
  new `Number` span kind (additive wire enum + theme tokens + contrast
  gate).
- Known document types (pdf, doc/docx, xls/xlsx, ppt/pptx, odt/ods/odp,
  epub) are detected core-side and reported on view answers; the desktop
  preview shows a type/size info card with an "Open in system viewer"
  action instead of a hex dump (explicit hex mode still available).
- New core command `file.open_system` opens a local file with the OS
  default handler, detached, with typed errors — mirroring the
  external-editor model and drivable from the CLI (P2).

## Capabilities

### New Capabilities

- `system-open`: opening a local file with the operating system's default
  handler as a detached process, with typed refusals for non-local paths
  and spawn failures.

### Modified Capabilities

- `desktop-viewer`: the quick-view requirement gains a clickable focused
  state with keyboard scrolling and defined exits; a new requirement adds
  the document-type info card presentation.
- `internal-viewer`: best-effort syntax spans expand (documented extension
  set + `Number` kind); view answers additionally report a detected
  document kind for a curated extension list.
- `command-registry`: `file.open_system` is registered with palette
  metadata like every other command.

## Impact

- **Rust:** `crates/helm-core` (viewer syntax rules, document-kind
  detection, command catalog + dispatch), `crates/helm-platform` (detached
  system-open spawn), `crates/helm-api` (additive `ViewSyntaxKind::Number`,
  document-kind field, command schema; public schema snapshot regenerated
  deliberately), `apps/helm-cli` (command exposure + tests).
- **Frontend:** `keys/keyboardRoute.ts` (focused-preview bypass),
  `overlays/QuickViewPane.tsx` + `FilePreview.tsx` (focusable, click,
  selected styling, document card), `styles`/tokens (`--syntax-number`,
  selected treatment reusing active-pane tokens), contrast gate list,
  vitest + Playwright specs.
- **Gates that stay green:** vitest, `check:contrast`, `check:row-motion`,
  `check:perf-baseline`, cargo workspace tests, Playwright suite.
- No new dependencies; no TUI changes (core additions are frontend-neutral).

## Decision record

This change is recorded as ADR-0082
(`docs/adr/0082-viewer-focus-is-frontend-state-document-kinds-are-answer-fields.md`).
