## Context

This is order 9 of [workspace-refresh](../../../design/workspace-refresh/PLAN.md),
after `workspace-find-redesign` (8a) completes and syncs. The user asked for a
terminal redesign comparable in quality to the desktop. The existing terminal
has shared core behavior, bounded windows, four themes and real PTY loops, but
its file rows, status prompts and task screens need a coherent composition.

[TUI.md](../../../design/workspace-refresh/TUI.md) defines geometry, state,
screen coverage and acceptance. [tui-preview.html](../../../design/workspace-refresh/tui-preview.html)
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
- Upstream work is active → implement only after order 8a syncs; reconcile this
  proposal's modifications with upstream changes to the same `helm-tui` spec.
- Terminal users control palettes/fonts → test controlled RGB contrast and
  state markers separately; disclose actual platforms and terminal captures.

## Migration Plan

Ship as one terminal frontend change after predecessors. Preserve theme IDs,
store schemas and command bindings; any required new binding is reviewed data.
No stored-data migration is anticipated. Rollback restores the previous TUI
binary using the same shared settings and stores. Review, commit and archive
only after tasks pass, then perform the required ADR judgment.

## Open Questions

Final terminal screenshots and proposed composition await visual review. The
design supplies concrete defaults; it does not mark itself approved. At task
1, record exact final operations/network API coverage and each reused harness
path. Any genuine infrastructure gap requires a scoped cost decision under
AGENTS.md; no new harness infrastructure is part of this planning change.
