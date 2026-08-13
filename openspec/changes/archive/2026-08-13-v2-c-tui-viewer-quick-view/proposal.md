## Why

The V2-c TUI shell can browse and control work over SSH, but it still cannot
read the selected file without leaving Helm. The core already provides bounded
streaming viewer and cursor-following quick-view sessions, so the next slice is
to make those proven paths usable in terminal layouts.

## What Changes

- Add an F3 full-screen TUI viewer for bounded text, hex, and image-metadata
  windows, with scrolling, horizontal clipping, mode switching, goto, and
  close behavior through the existing `view.*` commands.
- Add Ctrl+Q quick view that replaces the inactive pane at 80 columns or wider
  and replaces the visible list below 80 columns.
- Keep file-to-file navigation active during quick view while PgUp/PgDn and
  horizontal keys control the preview.
- Preserve the last successful bounded viewer payload across query failures,
  show honest directory/unreadable quick-view states, and restore pane state
  exactly when preview surfaces close.
- Add a release-binary pseudo-terminal product loop that proves viewer mode,
  bounded scrolling, mode change, close cleanup, cursor-following quick view,
  narrow replacement, resize restoration, and clean exit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `helm-tui`: add the full-screen viewer, wide/narrow quick-view presentation,
  input ownership, bounded-query, error, resize, and product-loop requirements.

## Impact

The implementation is centered in `apps/helm-tui`, with render, mode, layout,
and PTY acceptance updates. Existing `helm-api` view query shapes, core viewer
sessions, command ids, settings, and default keybindings are reused unchanged.
No dependency, public API schema, persistence format, desktop behavior, or
base/terminal keymap data change is planned.

## Decision record

No ADR — non-architectural change
