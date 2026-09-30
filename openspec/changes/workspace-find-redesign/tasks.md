## 1. Confirm foundations and reproduce the gaps

- [x] 1.1 Confirm workspace-network-recovery is completed and synced; reconcile final routes, shared chrome and find API metadata before implementation.
- [x] 1.2 Reproduce Advanced collapsing results and the missing pane exit in the native fixture; add failing geometry/wiring regressions using the four supplied screenshot cases.
- [x] 1.3 Add failing core tests for state restoration, inactive/moved/closed tabs, stale overlays, multiple fed tabs and no directory-session replacement; inventory viewport/quick-view consumers.

## 2. Expose safe close-results and authoritative state

- [x] 2.1 Implement typed find.close_results with optional TabId, exact lookup, missing-tab refusal and already-unfed no-op; clear only that overlay without navigation, history mutation, focus switch or cancellation.
- [x] 2.2 Refresh listing/chrome and quick view, preserve surviving cursor/selection/filter/sort and restore the underlying viewport with normal clamping; prove file actions no longer target the find hit.
- [x] 2.3 Add authoritative stopped/exhausted/failed outcome and bounded submitted-query metadata; preserve complete/phase behavior and reject stale replacement-session responses.
- [x] 2.4 Update API schemas, generated types, catalog/help snapshots, CLI/TUI consumers and compatibility notes; support metadata-only background observation without result-row fetches.
- [x] 2.5 Add real CLI find → feed → close → listing/search tests proving restored state and retained session; test stop/requery distinguishes partial from exhausted results.

## 3. Redesign criteria and results

- [x] 3.1 Build refresh header and main Search/Advanced/Saved tabs, short everyday criteria/results columns and Search-only narrow Criteria/Results navigation with independent scrolling, fixed actions and focus return; preserve all fields/defaults.
- [x] 3.2 Implement full-width Advanced/Saved pages, shared Search/Stop/status footer, keyboard tab navigation, owning-page inline validation, readable remote identity/full path access, active Advanced counts and filter summaries and submitted-versus-draft separation; prove rejected input retains valid results.
- [x] 3.3 Rebuild bounded result rows with filename/relative location, aligned size/date and match/cursor styling; retain full hit identity, paging and jump across long/multibyte names.
- [x] 3.4 Implement Ready/searching/stopped/complete/empty/error/stale states; protect results at 1280×800, 1024×768, narrow widths and enlarged text.

- [x] 3.5 Keep Maximum depth directly after Search scope and before Search in on the main left column; retain unlimited/0 semantics and exclude it from the Advanced count. Test placement, depth behavior, Search-page validation and all six everyday fields fitting at the standard desktop size.

## 4. Make dismissal and pane exit explicit

- [x] 4.1 Unify desktop Close/X/Escape/Alt+F7 hide behavior, retain drafts/session and expose bounded background Reopen/Stop; preserve nested Escape ownership and TUI cancellation semantics.
- [x] 4.2 Provide Stop search, scoped Discard search, Open containing folder and Show in pane; retain actionable state on failure and close only after successful core acceptance.
- [x] 4.3 Add dedicated results chrome with Edit search and Close results, separate from tab close; capture exact TabId and retain accessible narrow controls and command-menu access.
- [x] 4.4 Restore ordinary chrome/viewport; test inactive clicks, focus/tab races, late responses, repeated close, quick view and local refusal errors.
- [x] 4.5 Keep fed-overlay sort/selection/filter restrictions truthful; prove file tools use full hit paths before close and restored real paths afterward.

## 5. Verify and finish

- [x] 5.1 Run affected core/API/CLI/TUI tests, find/pane frontend tests, scoped Clippy, formatting and frontend checks; omit unrequested soak targets.
- [x] 5.2 Extend find-form-jump, find-failed-root and native helpers for Advanced, stop/hide/reopen, feed/close, inactive targeting and underlying-state preservation; assert domain outcomes.
- [x] 5.3 Capture F01–F15 in Daylight/Night and supplemental Dark/System, narrow splits, keyboard-only and enlarged-text states; record provenance, comparisons and actual e2e under design/workspace-refresh/evidence/workspace-find-redesign/.
- [x] 5.4 Update user-guide, running-helm, command/keymap docs, PLAN/AGENT-INDEX and TUI handoff for close-results and intentional desktop Escape change; record platform limits.
- [ ] 5.5 Review/fix findings, commit, then archive only after tasks and product/visual acceptance pass; run archive-to-adr judgment for the overlay/API decision and commit the archive.

Task 5.5 progress, September 30: four review findings are fixed with failed-first
regressions and passing scoped checks; see the
[review evidence](../../../design/workspace-refresh/evidence/workspace-find-redesign/review/README.md).
Visual acceptance remains open under [comparison section 2](../../../design/workspace-refresh/evidence/workspace-find-redesign/visual/comparison.md#2-visible-departures-from-the-approved-references-need-the-users-decision).
Archive/spec sync and archive-to-ADR judgment follow that decision; task 5.5
remains unchecked until those steps finish.

## 6. Expanded search criteria (September 9 design; implement before section 5)

- [x] 6.1 Define the shared typed criteria model, legacy-argument mapping and limits; reject contradictory flags. Update API/catalog/generated types and CLI/TUI args together.
- [x] 6.2 Test then implement current/both/selected/custom folder roots (max 16), snapshot scope at submission, deduplicate overlaps by provider identity and retain per-root status; CLI proves no repeated visits.
- [x] 6.3 Test then implement file/folder basename exclusions, prune-before-list counters, explicit hidden semantics and common-project preset; no new default exclusions or directory-link following.
- [x] 6.4 Add exact/pattern/regex and relative-path matching with separate name/content case flags, field-local errors and documented Unicode/regex semantics; retain old shared flags for legacy callers.
- [x] 6.5 Add versioned extension groups with example, calendar date ranges and editable older-than ages; test timezone/DST boundaries, inclusive size bounds and unknown metadata with the controlled clock.
- [x] 6.6 Add negative text rule and bounded UTF-8 content handling; regression tests cover chunk-boundary matches, invalid encoding, unreadable files, size/read limits and cancellation. CLI proves unreadable files never become negative hits.
- [x] 6.7 Expose paged skipped-reason details and per-root failure/partial coverage; test mixed root failures and distinguish name-only searches from content reads.

## 7. Reusable criteria and useful result inspection (before section 5)

- [x] 7.1 Define saved-searches.json schema/config root/example and typed persistence errors; core supports list/save/load/rename/delete (100 entries, 120-byte names), atomic writes and unknown-version preservation.
- [x] 7.2 Add bounded recent criteria (10), opt-in recording, clear/disable, duplicate-name handling and scope-on-load semantics; saved connection IDs resolve unavailable roots without leaking credentials.
- [x] 7.3 Prove saved round-trip and failure retention through CLI; wire desktop Saved/Recent, Reset criteria and truthful save feedback. Load only changes the draft; it never starts a search.
- [x] 7.4 Introduce stable hit identity/session generations and bounded core result refinement/sort/counts; test more than one window, equal-key ties, incoming hits, cursor retention, stale jumps and no additional traversal.
- [x] 7.5 Add CLI refine/sort/page/jump product loop and update legacy index compatibility; expose the same shared commands to TUI. Keep fed-pane sort/selection restrictions explicit.
- [x] 7.6 Wire desktop result toolbar and F3 text context using bounded viewer reads; test late responses, changed files, unsupported previews, nested Escape and focus restoration.
- [x] 7.7 Build upgraded everyday fields and full-width Advanced/Saved tabs, active-option counts, retained page/result state and summaries and multi-root controls with full submitted-versus-draft separation; document Show in pane feeds all collected matches, not only filtered rows.
- [x] 7.8 Extend native acceptance to F11–F15 plus invalid dates/regex, saved conflicts/failures, no-result refinement, narrow/text-enlarged layouts and scoped preview; record real e2e evidence before section 5 completion/archive.
