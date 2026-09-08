## 1. Confirm foundations and reproduce the gaps

- [ ] 1.1 Confirm workspace-network-recovery is completed and synced; reconcile final routes, shared chrome and find API metadata before implementation.
- [ ] 1.2 Reproduce Advanced collapsing results and the missing pane exit in the native fixture; add failing geometry/wiring regressions using the four supplied screenshot cases.
- [ ] 1.3 Add failing core tests for state restoration, inactive/moved/closed tabs, stale overlays, multiple fed tabs and no directory-session replacement; inventory viewport/quick-view consumers.

## 2. Expose safe close-results and authoritative state

- [ ] 2.1 Implement typed find.close_results with optional TabId, exact lookup, missing-tab refusal and already-unfed no-op; clear only that overlay without navigation, history mutation, focus switch or cancellation.
- [ ] 2.2 Refresh listing/chrome and quick view, preserve surviving cursor/selection/filter/sort and restore the underlying viewport with normal clamping; prove file actions no longer target the find hit.
- [ ] 2.3 Add authoritative stopped/exhausted/failed outcome and bounded submitted-query metadata; preserve complete/phase behavior and reject stale replacement-session responses.
- [ ] 2.4 Update API schemas, generated types, catalog/help snapshots, CLI/TUI consumers and compatibility notes; support metadata-only background observation without result-row fetches.
- [ ] 2.5 Add real CLI find → feed → close → listing/search tests proving restored state and retained session; test stop/requery distinguishes partial from exhausted results.

## 3. Redesign criteria and results

- [ ] 3.1 Build refresh header, criteria/results columns and narrow Criteria/Results navigation with independent scrolling, fixed actions and focus return; preserve all fields/defaults.
- [ ] 3.2 Implement Advanced/inline validation, readable remote identity/full path access, collapsed filter summaries and submitted-versus-draft separation; prove rejected input retains valid results.
- [ ] 3.3 Rebuild bounded result rows with filename/relative location, aligned size/date and match/cursor styling; retain full hit identity, paging and jump across long/multibyte names.
- [ ] 3.4 Implement Ready/searching/stopped/complete/empty/error/stale states; protect results at 1280×800, 1024×768, narrow widths and enlarged text.

## 4. Make dismissal and pane exit explicit

- [ ] 4.1 Unify desktop Close/X/Escape/Alt+F7 hide behavior, retain drafts/session and expose bounded background Reopen/Stop; preserve nested Escape ownership and TUI cancellation semantics.
- [ ] 4.2 Provide Stop search, scoped Discard search, Open containing folder and Show in pane; retain actionable state on failure and close only after successful core acceptance.
- [ ] 4.3 Add dedicated results chrome with Edit search and Close results, separate from tab close; capture exact TabId and retain accessible narrow controls and command-menu access.
- [ ] 4.4 Restore ordinary chrome/viewport; test inactive clicks, focus/tab races, late responses, repeated close, quick view and local refusal errors.
- [ ] 4.5 Keep fed-overlay sort/selection/filter restrictions truthful; prove file tools use full hit paths before close and restored real paths afterward.

## 5. Verify and finish

- [ ] 5.1 Run affected core/API/CLI/TUI tests, find/pane frontend tests, scoped Clippy, formatting and frontend checks; omit unrequested soak targets.
- [ ] 5.2 Extend find-form-jump, find-failed-root and native helpers for Advanced, stop/hide/reopen, feed/close, inactive targeting and underlying-state preservation; assert domain outcomes.
- [ ] 5.3 Capture F01–F10 in Daylight/Night and supplemental Dark/System, narrow splits, keyboard-only and enlarged-text states; record provenance, comparisons and actual e2e under design/workspace-refresh/evidence/workspace-find-redesign/.
- [ ] 5.4 Update user-guide, running-helm, command/keymap docs, PLAN/AGENT-INDEX and TUI handoff for close-results and intentional desktop Escape change; record platform limits.
- [ ] 5.5 Review/fix findings, commit, then archive only after tasks and product/visual acceptance pass; run archive-to-adr judgment for the overlay/API decision and commit the archive.
