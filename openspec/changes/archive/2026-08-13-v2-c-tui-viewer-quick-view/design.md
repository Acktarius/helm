## Context

`helm-tui` now has a responsive, themed shell with explicit input modes, live
filtering, queue progress, and a full job panel. It already resolves F3 and
Ctrl+Q through core's composed keymap, but successful viewer commands have no
terminal presentation. Core and `helm-api` already own the required domain
state: independent full-view and quick-view `ViewerSession`s, bounded text and
hex windows, image metadata, mode/goto commands, and typed disabled/no-session
errors.

The TUI must reuse those contracts without caching an unbounded file or
creating a second viewer model. It must also remain useful on ordinary SSH
terminals, including widths below 80 columns and terminals with no image
protocol.

## Goals / Non-Goals

**Goals:**

- Make F3 a complete keyboard-driven text, hex, and image-metadata viewer.
- Make Ctrl+Q a cursor-following preview at wide and narrow terminal widths.
- Keep every read bounded to the current viewport and core authoritative.
- Preserve pane state exactly across viewer/preview open, resize, and close.
- Give each active surface unambiguous key ownership and actionable failures.
- Prove the production input, command, query, render, resize, and cleanup paths
  through the real release binary in a pseudo-terminal.

**Non-Goals:**

- Terminal image protocols, editing, find-within-view, wrapping, bookmarks, or
  new syntax themes.
- Search, connection, multi-rename, palette, hotlist, or history TUI chrome.
- Static packaging or the final real-SSH release gate.
- New API shapes, viewer semantics, settings, dependencies, or key bindings.
- A generic overlay/widget framework for later surfaces.

## Decisions

### Add an explicit full-view mode; keep quick view inside browse

`UiMode` gains a full-view state containing the domain offset, horizontal
offset, last successful bounded `ViewResult`, and an optional goto prompt.
This mode owns all input until a successful `view.close`. Quick view remains a
browse presentation state because normal cursor movement must keep selecting
files while the preview follows.

A generic overlay framework was rejected because only the full viewer needs
exclusive input. Search and connections have not yet established compatible
state shapes. Folding both surfaces directly into the pane renderer was
rejected because it would mix browse and viewer input/data ownership.

### Keep core commands and bounded queries authoritative

F3 enters full view only after the resolved `view.open` command succeeds.
Mode and goto actions dispatch `view.set_mode` and `view.goto`, then request a
fresh viewport-sized `Query::View`. Ctrl+Q dispatches the resolved
`view.quick_toggle` command; enabled state and content are determined by fresh
`Query::QuickView` results and typed errors. Cursor movement continues through
the normal core command path before the preview is re-queried.

The TUI may retain one last-good bounded result to avoid blanking the screen on
a transient error. It must label that payload stale and must never use it as
the source of current mode, path, or cursor truth after a failed transition.
Unbounded frontend reads and frontend-derived viewer sessions were rejected.

### Use one pure viewer projection module

A focused module maps `ViewResult` payloads into terminal lines, clips them by
horizontal offset, calculates saturating row/page movements, and formats
metadata and empty/error states. It does not query core or own application
state. `App` coordinates command dispatch and queries; the layout module owns
geometry; render helpers consume the projection.

This keeps the growing `app.rs` coordinator from absorbing payload formatting
and makes bounded movement/error behavior testable without a terminal.

### Give full view and quick view different navigation contracts

In full view, Up/Down move one content row, PgUp/PgDn move one viewport,
Left/Right change horizontal presentation offset, and Home resets both. The
keys `t`, `h`, `i`, and `a` select text, hex, image, and auto via
`view.set_mode`; `g` owns a numeric goto prompt. F3 and Esc close through
`view.close`.

In quick view, ordinary cursor keys retain their browse meaning and refresh the
preview after successful movement. PgUp/PgDn and Left/Right control only the
preview; Home resets its preview offsets. This exception is local presentation
behavior only—the Ctrl+Q toggle and file selection still use core commands.
Making all keys scroll preview was rejected because it would prevent rapid
file-to-file inspection.

### Replace the appropriate content region at each width

At 80 columns or wider, quick view replaces only the inactive pane. Below 80
columns, it replaces the single visible list with a full-width preview until
toggled off. Full view always owns the main content rectangle. Both retain the
queue strip and status line, and minimum-size geometry issues no zero-length
listing or view query.

Resize changes presentation only. Neither pane's path, cursor, selection,
filter, tabs, nor listing session is replaced. Hiding quick view below 80 or
compressing list and preview together was rejected because both make the
preview unusable on common SSH widths.

### Render image information without a terminal image protocol

Image payloads show detected format, dimensions, file size, and whether core
provided bounded preview bytes. The bytes are not decoded or emitted to a
terminal protocol in this change. This is portable across plain terminals and
keeps new dependencies out of the slice.

### Prove the workflow through the release binary

Extend the committed dependency-free PTY approach with distinct text and
binary fixtures. Drive real keys through F3 open, scrolling, hex mode, close,
Ctrl+Q enable, cursor-follow, narrow replacement, resize restoration, toggle
off, and `q`. Assertions cover visible fixture-specific content, absence after
close/toggle, and clean process exit so static labels or successful no-ops
cannot pass.

## Risks / Trade-offs

- **`app.rs` remains the coordinator for another surface** → keep projection,
  clipping, movement, and geometry in focused pure modules; reject unrelated
  refactors.
- **Quick-view state is inferred through a query whose disabled and no-file
  cases are both errors** → handle `QuickViewDisabled` as off and
  `NoViewerSession` as enabled-with-no-preview; test the distinction through
  real cursor movement.
- **Mode/goto commands and subsequent queries can fail separately** → update
  presentation state only from successful fresh results and retain a clearly
  stale last-good payload on refresh failure.
- **Terminal dimensions can change between input and draw** → compute query
  lengths from the current nonzero content rectangle with saturating bounds;
  resize is presentation-only.
- **PTY assertions can become timing-sensitive** → wait for observable output
  transitions and core/file state, never fixed sleeps, and keep the loop serial.
- **Image preview bytes tempt protocol-specific scope growth** → render only
  metadata and preview availability; defer actual pixels explicitly.

## Migration Plan

No data or API migration is required. Add the pure projection and layout rules,
then full-view lifecycle, then quick-view presentation, and finally the PTY
product loop. Existing settings, sessions, keymaps, viewer sessions, and queue
journals remain compatible. Rollback is a code revert with no stored-data
conversion.

## Open Questions

None. Search, connection management, terminal image protocols, static
packaging, and real-SSH acceptance remain separate V2-c changes.
