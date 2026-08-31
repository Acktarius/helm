# perf-scroll-and-flicker

## Why

Two user-reported responsiveness defects make large directories painful to
work in. Holding Up/Down/PgUp/PgDn scrolls far below the OS key-repeat rate:
every keypress pays three serialized IPC round trips (chord resolve → execute
→ window refetch), and the resolver then discards most auto-repeat presses
outright once the queue backs up. Separately, when any tab is streaming a
huge (100k+ entry) enumeration, the visible pane's cursor and selection
highlight blink on and off until the stream settles: every batch event
triggers a whole-workspace refetch plus forced window refetches in both
panes, and a rescan-moved enumeration epoch makes every window query answer
"no cursor, nothing selected" until the next command reconciles the tab.

## What Changes

- Held movement keys are **coalesced, never dropped**: while a movement
  dispatch is in flight, adjacent presses in the same direction combine into
  a multi-row core command (`cursor.page_up/page_down {rows}`), while direction
  changes and `cursor.first/last` keep their order. The drop-shedding rules
  (`MOVEMENT_BACKLOG_LIMIT`, `STALE_MOVEMENT_MS`) are removed with them.
- Bare chords that core resolves to supported cursor movement commands cache
  that resolution for the duration of a physical key hold, eliminating the
  per-repeat `ResolveChord` round trip without bypassing user keymap rebinds.
- The ADR-0079 optimistic cursor preview extends to PgUp/PgDn and to presses
  absorbed by the coalescer, so the highlight glides at input rate.
- The file panel's forced window refetch fires only when the tab's revision
  or total actually **changes value**, not on every workspace snapshot
  identity change; the shell's whole-workspace refetch on listing events
  becomes single-flight with one trailing rerun.
- `Query::ListWindow` reconciles the queried tab's enumeration epoch (the
  same basename rebind + size-job cancellation the command path performs)
  before answering, so a rescan no longer blanks the cursor/selection until
  the next keystroke.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `desktop-shell`: held-key movement handling — auto-repeat presses of bare
  movement chords are coalesced into multi-row commands instead of shed;
  per-hold resolution caching; paging joins the optimistic preview.
- `file-panel`: refresh discipline under listing-event storms — a workspace
  snapshot refresh that changed nothing for a tab forces no window refetch;
  background streaming in another tab must not disturb the visible pane.
- `selection-model`: the bounded list-window query becomes a reconciling
  access — after a rescan it rebinds and answers like the command path,
  instead of reporting an absent cursor and selection until the next command.

## Impact

- Frontend (`apps/helm-desktop/frontend`): `keys/resolver.ts`,
  `keys/keyboardRoute.ts`, `main.tsx` (listing-event handler, preview
  wiring), `panel/FilePanel.tsx`, `panel/cursorPreview.ts`.
- Core (`crates/helm-core`): `workspace/find.rs` (`query_list_window`),
  `workspace/tab.rs` (epoch sync reuse), no wire-format changes.
- helm-tui and helm-cli benefit from the core query fix unchanged; their key
  handling is untouched.
- No high-risk surface (no money/auth/contracts/migrations).

## Decision record

This change is recorded as ADR-0087
(`docs/adr/0087-held-movement-keys-coalesce-instead-of-shedding.md`)
and ADR-0088
(`docs/adr/0088-list-window-query-reconciles-enumeration-epoch.md`).
