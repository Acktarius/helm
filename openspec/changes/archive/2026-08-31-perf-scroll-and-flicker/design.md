# perf-scroll-and-flicker — design

## Context

Diagnosis (verified in code, see the Forge session's brainstorm notes for the
full trace):

**Slow held-key scrolling.** One global keydown listener feeds
`ChordResolver.feed` (`keys/resolver.ts`), which serializes three IPC round
trips per press: `Query::ResolveChord` → `execute(id)` → a revision bump that
forces a `Query::ListWindow` refetch (`FilePanel.tsx:255`). The resolver sheds
auto-repeat: at most 2 unresolved presses per movement chord
(`MOVEMENT_BACKLOG_LIMIT`) and any press whose `event.timeStamp` is >300 ms
old (`STALE_MOVEMENT_MS`) is discarded. Under saturation the cursor advances
at round-trip rate, not repeat rate. Core already has multi-row relative moves
with the exact clamp semantics of N single steps:
`Workspace::cursor_page_up/page_down(rows)` (`workspace/cursor.rs:186-193`).
The pane's viewport row count is already available to the resolver via the
`pageRows` registry (`main.tsx:596`, `panel/viewports.ts`).

**Flicker under a streaming listing.** A 100k-entry enumeration lands in
~1024-entry batches, each emitting `ListingUpdated`. Per event, `main.tsx:2655`
bumps the tab's revision AND refetches the whole workspace resource; because
`FilePanel.tsx:255` tracks `[props.revision, props.total]` through the fresh
snapshot object, both panes run `fetchWindow(true)` per event even when their
values did not change. Separately, a `Rescan` (e.g. inotify overflow) bumps
the session's enumeration epoch; `Tab::cursor_view_index` (`tab.rs:401`) and
the selection decoration (`tab.rs:438`) then answer `None`/`false` on every
query until the next *command* reconciles via
`active_tab_mut → sync_enumeration_epoch`, which rebinds the cursor by its
stored basename. Queries never reconcile — but `Query::ListWindow` already
receives `&mut Workspace` and `query_list_window` (`workspace/find.rs:124`)
already mutates the tab (`try_rebind_pending`) precisely because "this is the
query the panels poll, so it is the earliest moment the landing can become
visible".

`selection-model/spec.md` permits lazy clearing "on the next access that can
mutate the tab — provided that no reader in the meantime can resolve a
superseded id". A reconciling query satisfies this: it clears/rebinds first,
then reads; superseded ids are never resolved.

## Goals / Non-Goals

**Goals:**

- Held Up/Down/PgUp/PgDn advance the cursor at input rate; no movement input
  is dropped; releasing the key stops movement promptly (bounded flush).
- A listing-event storm from any tab causes zero forced refetches in panes
  whose revision/total did not change, and the whole-workspace refresh
  coalesces to at most one in flight plus one queued.
- After a rescan, the panels' window query itself answers with the rebound
  cursor and decorated selection — no blank frames between rescan and the
  next keystroke.

**Non-Goals:**

- Moving keymap resolution or cursor state into the frontend.
- Re-adding event coalescing to the desktop event pump (deliberately removed,
  test-pinned).
- Optimizing `ListingSession::position_of` (sub-ms at 100k rows) or the
  per-landing session snapshot capture (its rate drops with coalescing).
- Changing helm-tui/helm-cli key handling.

## Decisions

**D1 — Coalesce repeats in the resolver layer; preserve movement order.** A
movement pump inside `ChordResolver` (or a sibling module used by it): when a
bare movement chord arrives while a movement dispatch is in flight, it joins
a small ordered queue. Adjacent relative moves in the same direction and
addressed pane combine into one run — Up and PgUp add upward rows, Down and
PgDn add downward rows. An opposite direction or a different addressed pane
starts a new run. Home/End replace earlier queued movement for their addressed
pane (an absolute jump makes those earlier same-pane moves irrelevant),
preserve other-pane work, and a later relative move starts or extends the run
after the jump. The pump drains
the queue in order as `cursor.page_up/page_down {rows}` and
`cursor.first/last` commands. Normal auto-repeat of one held key therefore
collapses to one multi-row dispatch per drain, while mixed directions keep
the exact end state of sequential presses even at a listing edge.

The queue classifies movement from core's resolved command id and normalized
arguments, not from the DOM key name alone. `cursor.up/down`,
`cursor.page_up/page_down`, and `cursor.first/last` are supported; page runs
use the resolved binding's explicit `rows` when present and the measured page
size of the addressed pane otherwise. If a user rebinds a named navigation
key to any other command, that press stays on the ordinary resolve-and-execute path and is never turned
into a cursor command by the frontend.

Each real dispatch publishes one executed outcome carrying its normalized
movement rows. Absorbed presses do not each trigger the shell's post-command
refresh. The one outcome for a combined page command carries the combined
row count through `keyboardRoute` to `handleExecutedCommand`, so the viewport
scrolls by the same rows core moved rather than blindly scrolling one measured
page from the command id alone.

A single signed net delta was rejected during the implementation re-check:
clamping makes it incorrect for mixed directions at an edge (at row 0, Up
then Down lands on row 1, while net zero stays on row 0). Widening the shed
limits was also rejected because it still drops input and still paces at
round-trip rate.

The `MOVEMENT_BACKLOG_LIMIT` and `STALE_MOVEMENT_MS` shed rules are removed.
A held key occupies one queued run regardless of repeat count; memory grows
only with direction changes, not with ordinary auto-repeat. No timer creates
new movement after release. Non-movement chords and pending multi-chord
sequences bypass the coalescer entirely; Shift-modified movement
(selection-extending in some presets) is not a bare movement chord and is
untouched.

**D2 — Per-hold resolution cache.** For a bare single-chord key that core
resolves to one of D1's supported cursor commands, the first `ResolveChord`
answer is cached by the physical hold. `Pending`, `Unbound`, and commands
outside that supported set are never cached for coalescing. Repeats that
arrive while the first resolution is still in flight share that resolution
rather than starting another query. The cache is consulted only while the
same physical key is held (cleared on `keyup` of that key, on window blur,
and on any non-movement feed). Rationale: the keymap cannot be edited mid-hold,
so no cross-cutting invalidation protocol is needed; this removes IPC #1 from
every repeat without making the frontend a second keymap. Alternative — a
global cache invalidated on keymap-mutating commands — rejected as a wider
consistency surface for no additional win.

**D3 — Preview at input rate.** `onWillExecute` already steps the ADR-0079
preview for `cursor.up/down`. Extend: page commands step ±rows, and every
press absorbed by the coalescer steps the preview immediately by its
contribution. The preview chain remains render sugar; authoritative
`cursor_index` still reconciles it. Flushed multi-row dispatches promise the
net landing index, matching `reconcilePreview`'s dispatch-order consumption.
A queued flush must not preview the same presses a second time. Absolute
Home/End markers must also reset or replace incompatible relative preview
state before later queued deltas are shown. Preview and failed-dispatch
cleanup use the command's addressed pane; an in-flight landing from another
pane is never inserted into an absolute preview chain.

**D4 — Value-memoized forced-refetch deps.** In `FilePanel.tsx`, wrap
`props.revision` and `props.total` in `createMemo` (default value equality)
and let the forced-`fetchWindow(true)` effect track the memos — the exact
pattern `tabIdentity`/`chromeIdentity` already use for the same reason. A
workspace refetch that changed neither value no longer forces a round trip in
that pane.

**D5 — Single-flight workspace refetch.** `onListingInvalidated` keeps
bumping the per-tab revision per event (cheap, local), but `void refetch()`
goes behind a single-flight-plus-one-trailing gate (same shape as
`fetchWindow`'s). Rationale: totals keep updating while streaming, but ~100
events collapse to a handful of `Query::Workspace` round trips. Alternative —
time-debounce — adds latency to the common single-event case; rejected.

**D6 — Reconciling list-window query in core.** `query_list_window` gains an
epoch reconcile for the queried tab before answering: call the tab's
`sync_enumeration_epoch`; when it reports a rescan, also cancel that tab's
outstanding directory-size job (`size_jobs.remove(&tab)`) exactly as
`active_tab_mut` does. Works for any queried tab (not just the active one) —
background tabs also stop answering blank after their own rescans. The
selection-model spec's lazy-clear allowance covers this (mutating access);
its delta adds the query to the named reconcile points.

## Risks / Trade-offs

- [A coalesced run lands as `page_up/page_down` even for held Up/Down] →
  each same-direction run shares `move_cursor_relative` clamp semantics;
  direction changes remain separate runs so edge behavior stays exact.
  Per-row side effects (quick-view sync, session capture) intentionally run
  once per run — quick view on intermediate rows was never observable under
  round-trip pacing.
- [Per-hold cache serves a stale resolution if a keymap edit lands mid-hold]
  → impossible via the UI (editing requires releasing the key); a
  programmatic rebind race would affect one flush at worst.
- [Reconciling in a query makes a read path mutate] → precedented by
  `try_rebind_pending` in the same function; the spec explicitly allows
  clearing on "the next access that can mutate the tab".
- [Coalescer changes felt behavior: releasing the key may finish queued
  movement after keyup] → the queue contains only presses already delivered,
  and an ordinary one-direction hold has at most the in-flight dispatch plus
  one combined run; no timer-driven continuation.

## Migration Plan

Frontend and core changes are independently landable; no wire-format or
persisted-state changes. Rollback = revert.

## Open Questions

None blocking — the storm's source tab (restored session vs. other pane) is
irrelevant to both fixes.
