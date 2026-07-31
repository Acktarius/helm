## Why

Dogfooding the desktop after Phase 3 shows the 2B-i shell is hard to use: the view does not follow the cursor, selection contrast is weak, every cursor key flickers the UI (full workspace refetch), and parent-directory navigation is unclear. Fix the high-friction gaps before more MVP phases rely on the GUI.

## What Changes

- Scroll the active panel so the core-reported cursor stays visible.
- Stop remounting / full-workspace refetch on pure cursor and selection chords; still refresh after path/listing changes (including parent).
- Strengthen selection / cursor contrast via design tokens.
- Confirm Backspace / Ctrl+PgUp → `nav.parent` remain live; document keyboard parent (no `..` row).

**Not in this change:** R9 frame-budget enforcement; command palette / hotlist / Playwright (2B-ii); synthetic `..` entry.

## Capabilities

### New Capabilities

_(none)_

### Modified Capabilities

- `file-panel`: scroll-follow cursor; avoid unnecessary full remount on cursor-only updates.
- `desktop-shell`: chord handling distinguishes listing-mutating vs cursor-only refresh.
- `keymap`: no binding changes expected; document parent chords if docs claim otherwise.

## Impact

- **Apps:** `apps/helm-desktop/frontend` (FilePanel, window math, main key handler, tokens/CSS).
- **Tests:** pure scroll-follow unit tests; frontend/resolver regression for parent; optional desktop Rust smoke.
- **Docs:** light note in `docs/running-helm.md` for Backspace / Ctrl+PgUp.

## Decision record

No ADR — non-architectural change
