## Context

The user's four screenshots show the existing ready/results/Advanced dialog
and a fed results pane. [FIND.md](../../../design/workspace-refresh/FIND.md)
records the design and [find-preview.html](../../../design/workspace-refresh/find-preview.html)
is a synthetic interactive study. Deliver after network recovery (8a) and
before TUI (9), preserving earlier desktop acceptance.

Source inspection finds a vertical flex form competing with results, a badge
with breadcrumbs as its documented exit, and a core directory session kept
alive underneath the overlay. No runtime fix is claimed in this planning pass.

## Goals / Non-Goals

**Goals:** a reference-family Find dialog with useful result space; distinct
stop/hide/discard/close-results behavior; safe pane-local restoration proven
through core, CLI and desktop. Preserve every existing filter and bounded query.

**Non-Goals:** a new search engine, multiple concurrent searches, sortable or
multi-selectable fed overlays, new providers, new theme IDs or dependencies.

## Decisions

1. **Separate criteria from results.** Wide dialogs use independently scrolling
   columns; narrow dialogs use Criteria/Results tabs. Merely increasing the
   old dialog's height cannot protect results when Advanced expands.
2. **Add a core close-results operation.** `find.close_results` accepts an
   optional opaque TabId, using the active tab only when omitted. It clears
   only that tab's overlay and refreshes affected projections. Calling
   `nav.goto` on the existing path risks history/reload/state changes;
   `find.cancel` would drop the shared session and affect other fed tabs.
3. **Preserve identity and view state.** Keep the existing directory session,
   cursor/selection/filter/sort/history and tab-specific scroll position with
   normal clamping. Recompute quick view after returning to real files.
   Closed IDs fail explicitly; already-unfed live tabs no-op; inactive-tab
   actions cannot move active focus. Late frontend responses are rejected by
   captured tab/request ownership, not patched into the newly active pane.
4. **Make dismissal consistent on desktop.** Close/X/Escape hide and retain;
   Stop retains partial results; Discard explicitly drops the global search.
   Background-search chrome gives Reopen/Stop. Preserve existing TUI Escape
   semantics and document the desktop change rather than silently sharing it.
5. **Observe state instead of guessing it.** Extend bounded find observations
   with authoritative completion reason and missing submitted-query metadata.
   Keep existing completeness/enumeration fields compatible. A stopped search
   must not become Complete after a fresh controller queries it; editing the
   form cannot relabel old results as a new query.
6. **Use existing seams.** Reuse FindController, overlay suppression/focus
   helpers, typed Exec/catalog path, pane projections and native find tests.
   No runtime CSS/DOM imitation of results or UI-owned search cancellation.

## Risks / Trade-offs

- Escape now retains a desktop search → explicit status/Stop/Discard, updated
  docs and tests, and no change to terminal Escape without separate scope.
- Core listing contents may change beneath results → preserve live state,
  reconcile IDs and clamp scroll normally; do not promise a frozen snapshot.
- Compact action overflow could hide the exit again → labelled Close results
  normally, accessible X plus action-menu entry at narrow widths, tested.
- API additions cross frontends → update snapshots/generated types, CLI/TUI
  exhaustive consumers and compatibility notes in the same implementation.
- Pending network work changes location observations → implement after sync,
  consume provider identity instead of formatting raw mount paths by guesswork.

## Migration Plan

No persisted schema changes are expected. Add command/catalog and find
observation fields with explicit compatibility notes, then desktop wiring and
TUI consumer updates. Deploy together; rollback restores the previous binary
without migrating settings. Archive after all tasks/product loops and visual
acceptance; perform the repository ADR judgment for the find API/behavior.

## Open Questions

Visual studies are proposed and reviewable, not approved app captures. Exact
completion-reason/query metadata shapes must be reconciled with the final
synced API at task 1; the required observable behavior is already specified.
