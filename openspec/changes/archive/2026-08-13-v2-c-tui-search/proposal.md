## Why

The V2-c TUI can browse, operate on files, inspect jobs, and view content, but it
still cannot run or act on the core recursive find workflow without leaving the
terminal. Core and CLI already provide bounded `FindSession` commands and queries;
this change makes that existing product path usable over SSH.

## What Changes

- Add an Alt+F7 full-screen search workspace with Name, Content, and Root fields.
- Render bounded, keyboard-navigable find results with honest progress, completion,
  slow, failure, empty, stale, and typed-error states.
- Let Alt+F7 hide and later resume a live core search without cancellation; let Esc
  cancel and prove the core session is removed.
- Add result jump and feed-to-listbox actions through the existing `find.*` commands,
  with success-only close and exact pane-state behavior.
- Adapt the same search hierarchy to wide, narrow, resized, and minimum terminal
  geometry through existing semantic themes.
- Add a dependency-free release-binary PTY loop proving start, results, paging,
  hide/resume, jump, feed, cancel, cleanup, and clean exit.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `helm-tui`: add the full-screen search form/results workspace, bounded refresh,
  hide/resume and cancel lifecycle, result actions, responsive rendering, and real
  PTY product-loop requirements.

## Impact

The implementation is centered in `apps/helm-tui`, with focused search state,
projection, layout, input, render, and PTY acceptance work. It reuses existing
`helm-api` `FindResult`/`Query::Find` shapes, core `FindSession`, `find.start`,
`find.cancel`, `find.jump`, and `find.feed_to_listbox` unchanged. No dependency,
public API schema, persistence format, desktop behavior, or keymap data change is
planned.

No ADR — non-architectural change
