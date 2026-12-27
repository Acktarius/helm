## Context

This is order 9 of [workspace-refresh](../../../../design/workspace-refresh/PLAN.md),
after `workspace-favorites-navigation` (8b) completes and syncs, transitively after Find (8a). The user asked for a
terminal redesign comparable in quality to the desktop. The existing terminal
has shared core behavior, bounded windows, four themes and real PTY loops, but
its file rows, status prompts and task screens need a coherent composition.

[TUI.md](../../../../design/workspace-refresh/TUI.md) defines geometry, state,
screen coverage and acceptance. [tui-preview.html](../../../../design/workspace-refresh/tui-preview.html)
provides synthetic, switchable screen studies, not runtime evidence.

## Goals / Non-Goals

**Goals:** make source/destination, selection, cursor and operation state easy
to scan; give every existing TUI task consistent, complete keyboard flows;
add the planned shared settings/help and viewer controls to the terminal;
retain portable, bounded behavior at wide, narrow and minimal sizes.

**Non-Goals:** change core operation/network policy, add providers or graphics
protocols, require mouse/special fonts, or copy desktop pixel geometry into
terminal rows. No new dependency or default theme is proposed.

## Decisions

1. **Use terminal cells as the design unit.** Keep the existing 80-column
   dual-pane threshold. Add aligned adaptive columns, active identity/path,
   one footer and live hints. Layout computes the final content rectangle
   before any window query. Copying desktop spacing would consume file rows;
   simply changing colors would leave today's hierarchy unchanged.
2. **Represent selection and cursor independently.** Two marker cells survive
   monochrome; semantic fills/foregrounds add clarity in RGB. Inherit finalized
   desktop colors through tested mappings and preserve System/ANSI behavior.
   Reverse-video alone cannot show both selection and cursor reliably.
3. **Keep task screens and input ownership explicit.** Jobs, find, viewer,
   settings and help use full-screen content; short prompts use bounded dialogs
   with fixed actions and scrollable bodies. Preserve task drafts, addresses
   and focus across resize/refresh. Extract shared presentation helpers only
   where several touched screens use them; avoid a generic UI framework.
4. **Consume the completed shared chain.** Operations and network observations
   stay core-owned. Queue rows retain stable IDs across Active/History updates;
   details are queried only for the selected visible job. Network controls
   address the final route/attempt IDs and retain trust and cancellation rules.
   A second terminal-specific engine or retry loop is explicitly excluded.
5. **Expose existing shared settings and help.** Reuse typed settings, live
   registry and terminal keymap. Handle save errors locally, preserve other
   frontend preferences and label desktop-only appearance controls. Viewer
   search/goto reuse shared commands. Any absent contract must be recorded in
   additional deltas and proved through CLI before implementation proceeds.
6. **Prove appearance and wiring separately.** Ratatui buffers check cells,
   styles and layout; existing real-binary PTY loops check domain effects and
   terminal recovery. Capture representative terminal renders for visual
   inspection. Browser design studies cannot prove terminal behavior.

## Risks / Trade-offs

- Extra chrome reduces visible rows → retain at least 15 idle rows at 80×24;
  collapse optional bands for short terminals and retain the 24×6 browse floor.
- Unicode or terminal capabilities differ → display-width-aware clipping,
  escaped controls, ASCII/named-color fallback, no required icon font.
- Existing inline-prompt tests assume old geometry → keep domain assertions,
  deliberately update geometry expectations and add focus/resize regressions.
- Settings/network expansion could hide missing core behavior → inventory the
  final predecessor contracts first; add explicit shared deltas rather than
  inventing TUI-only persistence, endpoint identity or progress estimates.
- Upstream work is active → implement only after order 8b syncs; reconcile this
  proposal's modifications with upstream changes to the same `helm-tui` spec.
- Terminal users control palettes/fonts → test controlled RGB contrast and
  state markers separately; disclose actual platforms and terminal captures.

## Migration Plan

Ship as one terminal frontend change after predecessors. Preserve theme IDs,
store schemas and command bindings; any required new binding is reviewed data.
No stored-data migration is anticipated. Rollback restores a TUI binary compatible with the completed 8b favorite/API
schemas, using the same shared settings and stores; a pre-8b binary requires the
explicit hotlist backup/rollback procedure from that change. Review, commit and archive
only after tasks pass, then perform the required ADR judgment.

## Open Questions

Final terminal screenshots and proposed composition await visual review. The
design supplies concrete defaults; it does not mark itself approved. At task
1, record exact final operations/network API coverage and each reused harness
path. Any genuine infrastructure gap requires a scoped cost decision under
AGENTS.md; no new harness infrastructure is part of this planning change.

## Favorites handoff from order 8b

Consume `workspace-favorites-navigation` after it completes and syncs. Core owns stable favorite/group identity, v2 persistence, aliases/quick slots, matching/ranking, session recents, completion and captured destination intents. Terminal presentation SHALL not rebuild those rules or persist a separate collection. The terminal picker opens from the live hotlist binding with search focused, exposes source filters and named pane/tab actions, preserves source selection for other-pane opening, and shows complete targets through a scrollable detail view.

Add a separate favorites editor using shared mutation/revision/Undo commands with explicit Save/Cancel and dirty-draft protection. Preserve query, selected IDs and drafts across resize; use terminal-safe bindings and visible action hints rather than assuming Ctrl+Enter/Alt+Enter are distinguishable in every terminal. Cover empty, duplicate-label, no-match, limit/store conflict, disconnected/forgotten connection and stale-tab recovery. Extend the real PTY loop and cell snapshots to demonstrate exact target listing and persisted records; record Favorites views as an extension to T01–T08 before visual acceptance.
