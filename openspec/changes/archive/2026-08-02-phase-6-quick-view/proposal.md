## Why

Slice 6b shipped the streaming `ViewerSession` (ADR-0042) but deferred Ctrl+Q
quick view — one of Total Commander's most-loved features and now cheap to
land. Operators need the inactive pane to preview the file under the active
cursor without opening F3, with a toggle that restores the normal listing
presentation.

## What Changes

- Add a **quick-view overlay** on the workspace: when enabled, a dedicated
  `ViewerSession` (same type as 6b) tracks the active-pane cursor file and is
  the headless contract for "inactive pane shows preview."
- Toggle via `view.quick_toggle`; default keymap **`Ctrl+Q`**.
- Live sync: cursor moves while QV is on refresh the QV session to the new
  path (directories → no preview session; mode stays on).
- Disable drops the QV session; **inactive pane listings are never destroyed**
  (overlay model).
- F3 `viewer_session` remains independent (both may coexist).
- `helm-cli` product loop + e2e; docs / MVP-PLAN 6c notes; ADR judgment at
  archive.

**Not in this change:** desktop/TUI pane chrome, VFS seek, F4 editor, merging
QV into the F3 session field.

## Capabilities

### New Capabilities

- `quick-view`: Ctrl+Q inactive-pane live preview overlay over `ViewerSession`;
  toggle + cursor sync; restore listing without destroying sessions.

### Modified Capabilities

- `command-registry`: Register `view.quick_toggle` with palette title / args.
- `keymap`: Default binding `Ctrl+Q` → `view.quick_toggle`.
- `internal-viewer`: Allow a second optional workspace `ViewerSession` for
  quick view (F3 session semantics unchanged).

## Impact

- **Crates:** `helm-core` (workspace QV state, sync hooks, catalog),
  `helm-api` / CLI query shapes as needed, `helm-cli` tests + e2e script,
  docs/MVP-PLAN; FakeVfs tests.
- **Downstream:** frontends later render inactive pane from
  `quick_view_enabled` + QV window query; P2 done via `helm-cli`.
- **Deps:** none new — reuse ViewerSession I/O.

## Decision record

This change is recorded as ADR-0043
(`docs/adr/0043-quick-view-overlay-session.md`) — quick view is a second
optional ViewerSession overlay beside F3; listings preserved; live sync on
cursor/nav/find; Ctrl+Q + helm-cli product loop.
