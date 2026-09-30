## Why

The supplied desktop screenshots show an outdated Find dialog, results squeezed almost out of view by Advanced filters, and a fed results pane with no obvious exit. Finish the desktop refresh with a coherent search workspace and a direct return to the underlying folder before the planned TUI redesign.

## What Changes

- Add order 8a, `workspace-find-redesign`, after network recovery and before order 9 (TUI).
- Use dialog-level Search, Advanced and Saved searches tabs. Keep everyday criteria beside results in Search, including Maximum depth directly after Search scope; give specialist controls full-width pages and retain result state when switching. Search/Stop and status remain reachable on every page.
- Preserve every existing search filter, bounded result window and shared engine behavior; improve path presentation, field errors, running/stopped/empty/failure states and clear action labels.
- Make Close/X/Escape consistently hide the desktop dialog while retaining the session; Stop retains partial results, and an explicit Discard search action cancels/drops the session. This deliberately changes desktop Escape behavior; the TUI keeps its existing cancellation contract.
- Add a visible **Close results** control in fed-pane chrome and a shared `find.close_results` command addressed to a captured tab. Restore the real directory listing without navigation, tab closure or cancellation of the shared find session.
- Add core/API/CLI/desktop regression and product-loop tasks, plus a TUI command consumer and downstream redesign handoff.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-find`: redesigned query/results layout, consistent dismissal, explicit results-pane exit and state acceptance.
- `find-files`: tab-addressed exit from the find-results overlay, preserving the underlying listing and shared session.
- `frontend-api`: discoverable typed close-results command and authoritative distinction between stopped and fully completed searches.

## Impact

Touches planned work in `helm-core` find/tab commands, `helm-api` observations/catalog snapshots, CLI workspace dispatch, desktop Find controller/dialog/pane chrome and TUI catalog consumption. No new provider, search engine, dependency or persisted session schema is proposed. Existing safety restrictions on fed results remain.

Design: `design/workspace-refresh/FIND.md`; interactive synthetic mockup: `find-preview.html`. Planning e2e is `notApplicable` — no product code changes in this proposal. Implementation stays pending; earlier desktop work remains complete.

## September 9 scope extension: useful search parity

The user requested upgrading the design and preview first. The cited
`design/workspace-refresh/FIND-RESEARCH.md` prioritizes features from the supplied
Total Commander screenshots and Directory Opus, Double Commander, Dolphin,
Finder and Everything documentation. Add saved/recent criteria, explicit multiple
roots and selected-folder scope, early exclusions, file-type/date filters,
independent name/content matching, negative text search with honest skip coverage,
and bounded result refinement/sort/preview to the planned 8a implementation.

This expands `find-files`, `desktop-find` and `frontend-api` beyond presentation:
core traversal/query identity, structured saved-search persistence and CLI/TUI
consumers need corresponding work. The previous “no persisted schema” statement
is superseded by a versioned saved-search schema; existing session schema stays
unchanged. Indexing, document extraction, archive members, duplicate detection,
platform metadata plugins and general Boolean rule trees are explicitly deferred.
No dependency is selected here. Product implementation and all acceptance tasks
remain pending; this planning change is not ready to archive.

## Completion — September 30, 2026

Implementation, failed-first review fixes and scoped core/API/CLI/desktop/TUI
verification are complete. Native Windows evidence and the recorded visual
departures/limits were accepted by the user before archive. Linux and macOS
coverage is limited to the runs explicitly recorded in the evidence.
The desktop-find, find-files and frontend-api deltas are synced to main specs.
See [review evidence](../../../../design/workspace-refresh/evidence/workspace-find-redesign/review/README.md).

## Decision record

This change is recorded as [ADR-0117](../../../../docs/adr/0117-find-dismissal-and-tab-overlay-exit-are-separate.md)
(Find dismissal and tab overlay exit are separate) and
[ADR-0118](../../../../docs/adr/0118-core-owns-reusable-find-criteria-and-result-identity.md)
(Core owns reusable Find criteria and result identity).
