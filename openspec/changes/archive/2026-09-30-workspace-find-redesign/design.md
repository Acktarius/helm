## Context

The user's four screenshots show the existing ready/results/Advanced dialog
and a fed results pane. [FIND.md](../../../../design/workspace-refresh/FIND.md)
records the design and [find-preview.html](../../../../design/workspace-refresh/find-preview.html)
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

1. **Separate everyday search from advanced tasks.** Dialog-level Search,
   Advanced and Saved searches tabs replace the crowded expanding sidebar.
   Search keeps six common fields beside results, with Maximum depth directly
   after Search scope and before Search in; Advanced and Saved use the
   full body width. Returning restores result state without a new query. Keep
   Search/Stop and current status in a shared footer; narrow Criteria/Results
   navigation appears only within Search. Invalid input opens its owning tab.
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

## September 9 capability extension (supersedes narrower impact above)

The user chose design/preview first. FIND.md's capability-upgrade section is the
full behavioral design; FIND-RESEARCH.md records primary-source comparisons.
Retain the visual world and single shared search session. Add these decisions:

1. **One typed criteria model in core.** Add up to 16 root identities, explicit
   name mode/path target, independently scoped matching flags, exclusions,
   hidden handling, extension groups, dates and negative content rules. Preserve
   omitted legacy arguments and shared-flag behavior; reject contradictory old
   and new arguments with clear errors. Resolve current/selected/both-pane roots
   and relative dates atomically on submission; an unsent draft is not observation.
2. **Prune before reading.** Excluded folder basenames prevent descent. Overlapping
   roots use provider-qualified canonical identity, with cycle/duplicate protection
   and no new directory-link traversal. Date range boundaries carry local zone;
   bounds, missing metadata, UTF-8 errors and scan limits are explicit outcomes.
   Negative content requires a completed read; skipped files cannot match it.
3. **Persist criteria, not results.** A versioned, bounded, atomic-write
   saved-searches.json under the documented user config root owns up to 100 named
   searches. Ship schema/example; never overwrite an unknown schema. Saved names
   have a 120-byte UTF-8 bound. Recent criteria are capped at 10 with clear/disable;
   persistence of history is opt-in, and explicit saved criteria may contain text.
   Saved connection roots use shared connection identities, never credentials.
4. **Refine the whole collected set in core.** Keep frontend windows bounded to
   50 rows. Add stable hit IDs, filtered/total counts and deterministic sort with
   a tie-breaker; snapshot/generation metadata protects page, jump and preview
   when new hits arrive. Preserve old index-based calls on the legacy query view
   or reject stale versions explicitly. No frontend filtering of only one page.
5. **Read match context lazily.** Reuse viewer-backed bounded reads and report
   changed/unreadable/unsupported files. Carry hit/session/request identity so
   late responses cannot alter a different selection. No file read on every row.
6. **Keep pane restrictions explicit.** New refinement/sort belongs to the Find
   dialog. Show in pane feeds the collected session, including matches hidden
   by dialog refinement; fed overlays retain existing operation restrictions.

These decisions expand the earlier goals and migration plan: a new structured
saved-search file is required, with schema version handling and preserved unknown
files on rollback. Do not change existing persisted workspace sessions. No new
engine or library is selected at design stage; inspect tech-stack and ADRs before
choosing dependencies. The CLI proves every new behavior, and TUI shares the
criteria/query/preset commands without inheriting desktop Escape behavior.
