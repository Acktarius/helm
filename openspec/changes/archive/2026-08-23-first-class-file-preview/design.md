# Design: first-class-file-preview

## Context

Core already owns a capable `ViewerSession` (text/hex/image, encoding
detection, bounded windows, best-effort syntax spans) exposed through
`Query::View` (F3 session) and `Query::QuickView` (cursor-tracking session).
The desktop renders it twice, thinly: `ViewerOverlay.tsx` pages 50-line
windows with buttons; `QuickViewPane.tsx` shows only the first window and
reloads it after every executed command. Neither renders syntax spans. The
`desktop-viewer` spec already promises "virtualized scrolling" for F3 — the
current implementation does not meet its own spec. Quick-view enablement is a
shell-local signal, so it is invisible to `helm-cli` and lost on restart.

Recent hard-won constraints that shape this design (all fixed bugs in this
codebase, each with a regression test):
- manual-tick repaints freeze when background work updates state
  (find footer) → state machines must push change notifications;
- per-event fetches + latest-wins guards livelock under bursts
  (pane blanking) → single-flight with a trailing rerun;
- stale async responses must be generation-guarded (cursor preview,
  quick filter) or they paint the wrong content.

## Goals / Non-Goals

**Goals**
- One shared FilePreview component both surfaces mount; quality improvements
  land in both by construction.
- Scrollbar-over-whole-file virtualized windows for text and hex.
- Syntax spans, wrap toggle, selectable text, honest states.
- Quick-view enablement owned by core, persisted, CLI-drivable.
- Honest position percentage from window byte offsets.

**Non-Goals**
- Search-in-file, goto-line, next/prev match — separate change
  (`viewer-search-and-navigation`).
- New viewer modes, encoding override, editing.
- TUI quick-view (TUI consumes the same core state later; nothing here may
  block it).

## Decisions

**D1 — One component, two mounts.** `filePreview.ts` (pure controller) +
`FilePreview.tsx` (presentation) render a session surface addressed by a
`source` adapter: `{ kind: "view" }` queries `Query::View`; `{ kind:
"quick-view" }` queries `Query::QuickView`. The adapter is the only
difference between the surfaces; chrome (modal vs pane header) stays in the
existing components. Alternative — upgrading the two components separately —
was rejected: it is the current state, and it is why quality diverged.

**D2 — Virtualization reuses `panel/window.ts` arithmetic.** The row-window
math (visibleRowCount, windowFor, needsRefetch, overscan) is already pure and
row-height-agnostic; the preview scroller uses the same functions with the
preview's own row height and the file's total line/row count as `total`.
Total text lines are unknown until the file is fully indexed — the spacer
uses core's indexed-so-far count plus an `exhausted` flag: while not
exhausted, the scrollbar represents the indexed prefix and grows as scrolling
extends the index (same honesty rule as listing streams). Hex total rows are
`ceil(file_size / 16)` — exact from the start.

**D3 — Controller state machine, not manual ticks.** The controller exposes
`subscribe(listener)` (the pattern the find controller now uses) and commits
one coherent state per landed window: single-flight fetch + one queued
trailing rerun that re-reads the scroll position when it runs; a generation
counter drops responses from a superseded path/mode/session so a stale file
never paints.

**D4 — Quick-view enablement in core.** `Workspace` gains
`quick_view_enabled: bool`, flipped by the existing `view.quick_toggle`
command (today the command exists; the flag becomes core truth instead of a
shell signal). It rides `WorkspaceSnapshot` so the shell derives rendering
from core state, and persists as an optional session field (absent = false —
older files load unchanged). `helm-cli` shows it in workspace output; the
existing `exec view.quick_toggle` + `query quick-view` already give the CLI
the full loop.

**D5 — Debounced cursor-follow with stale guards.** The pane bumps a
revision per cursor-moving command (as today), but the preview controller
coalesces reloads: 120 ms trailing debounce, single-flight, and the response
carries the queried path — a landed window whose path differs from the
latest requested path is dropped. Rationale: held-arrow bursts move the
cursor ~8–30 times/second; one preview per pause is what the eye can use,
and the debounce keeps the serialized gateway free for the cursor commands
themselves.

**D6 — Byte position for percentage.** The wire already carries what the
percentage needs: every text line reports `byte_offset` and every hex row
reports `offset`, so the consumer derives position as
`first row's byte offset / file_size` — no new window-level field.
(An earlier draft specified a `window_start_byte` field; implementation
found it redundant.) What WAS missing is the extent: `ViewTextWindow`
gains `indexed_lines` (additive, schema-snapshotted, in CLI output) so a
scroll surface can size itself over the indexed prefix. An empty window
derives no position and shows none — honest, since there is nothing on
screen to locate. Alternative — estimating position from line numbers —
rejected as dishonest for variable-length lines.

**D7 — Syntax spans render as theme tokens.** Core spans (keyword / comment /
string) map to three CSS custom properties defined per theme with contrast
checked by the existing `check-contrast` gate. No client-side highlighting
engine; whatever core does not mark renders as plain text.

## Risks / Trade-offs

- [Text total unknown up front] → spacer tracks the indexed prefix +
  `exhausted`; scrollbar growth while scrolling is the honest behavior and
  matches how streamed listings already behave.
- [Quick-view reload cost on huge files] → first window only unless the user
  scrolls the preview; debounce collapses bursts; generation guard prevents
  wasted paints.
- [Session schema change] → optional field, absent-means-false; loader test
  proves an older file still loads (session-store spec already requires it).
- [Wheel-scroll focus split (wheel = preview, keys = active pane)] → wheel
  events target the hovered element natively, so no focus change is needed;
  the preview scroller is deliberately NOT in the tab order while mounted as
  a pane (F3 modal keeps its own keyboard).
- [Two surfaces, one component, different densities] → row height comes from
  a CSS token per surface, not a constant; the windowing math already takes
  it as input.

## Migration Plan

Additive schema changes only (`helm-api` snapshot updated in the same
commit; frontend types regenerate at build). Session field optional. The
shell's local `QuickViewShellState` is deleted after core state lands —
one change, no dual-write period. Rollback = revert the change; older
session files are unaffected either way.

## Open Questions

_None blocking. Wrap-state persistence (per session vs per surface, in
settings) is deferred to `viewer-search-and-navigation`; wrap starts as a
non-persisted per-mount toggle._
